use syscribe_model::{
    element::{ElementType, RawElement},
    resolver::Resolver,
    results::ResultsData,
    validator::ValidationResult,
};

// ── Executed-evidence verdict (issue #21) ──────────────────────────────────────

/// Aggregated executed-evidence verdict for a single TestCase.
///
/// Computed over the TestCase's `testFunctions[].function` references against an
/// ingested results sidecar:
///   * `Unknown` — the TestCase has no `testFunctions` (or no results are loaded);
///   * `Fail`    — any function's ingested verdict is `Fail`;
///   * `Pass`    — every function passed;
///   * `Unknown` — otherwise (some `Ignored`/`Missing`, none `Fail`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcVerdict {
    Pass,
    Fail,
    /// Everything passed or was waived on purpose, with a rationale on record: shown as waived, never as a pass.
    Waived,
    Unknown,
}

/// Aggregate a TestCase's ingested verdict. `None` results → `Unknown`.
///
/// A TestCase with `testFunctions:` is scored against those (automated,
/// `cargo-json`/`junit`-sourced verdicts). One with **no** `testFunctions` —
/// the norm for a manually/exploratorily-verified scenario with no
/// automatable equivalent — falls back to its Gherkin scenario titles against
/// any `session-log`-ingested verdicts (issue #113), so "verified" can mean
/// "covered by a recorded session that actually passed" there too, instead of
/// this always reading `Unknown` for want of a `testFunctions:` entry.
pub fn tc_verdict(tc: &RawElement, results: Option<&ResultsData>) -> TcVerdict {
    // A TestCase with its own `runsOn:` is judged on each of those environments (REQ-TRS-RESENV-001). Here the
    // entries are matched as written, so name the environments by id; a plan resolves them properly.
    let own: Vec<String> = tc.frontmatter.runs_on.iter().flatten().cloned().collect();
    let verdict = match results {
        Some(r) if !own.is_empty() && r.has_records() => syscribe_model::results::testcase_verdict_in_envs(tc, r, &own, &Default::default()),
        _ => syscribe_model::results::testcase_verdict(tc, results),
    };
    match verdict {
        syscribe_model::safety_case::Verdict::Pass => TcVerdict::Pass,
        syscribe_model::safety_case::Verdict::Fail => TcVerdict::Fail,
        syscribe_model::safety_case::Verdict::Waived => TcVerdict::Waived,
        syscribe_model::safety_case::Verdict::Unknown => TcVerdict::Unknown,
    }
}

// ── Shared helpers ────────────────────────────────────────────────────────────

/// The display label of an element type — its canonical name, exactly the
/// `type:` value an author writes (`ElementType::name`), so `list <Type>`
/// matches every type in the inventory and `show` never mislabels one (GH
/// #167: a hand-written table here lacked `Zone`, `TestPlan`, … and reported
/// them as `Other`). Only the unrecognised-type fallback reads `Other`.
pub fn type_label(et: &ElementType) -> &'static str {
    match et {
        ElementType::Unknown => "Other",
        other => other.name(),
    }
}

/// Whether an element's type matches a `list <Type>` argument: the type's
/// label (its canonical name), compared case-insensitively.
fn type_matches(et: Option<&ElementType>, type_filter: &str) -> bool {
    tl(et).eq_ignore_ascii_case(type_filter)
}

fn yaml_first_string(v: Option<&serde_yaml::Value>) -> Option<&str> {
    match v? {
        serde_yaml::Value::String(s) => Some(s.as_str()),
        serde_yaml::Value::Sequence(seq) => seq.first()?.as_str(),
        _ => None,
    }
}

fn tl(et: Option<&ElementType>) -> &'static str {
    et.map(type_label).unwrap_or("?")
}

fn yaml_strings(v: &serde_yaml::Value) -> Vec<String> {
    match v {
        serde_yaml::Value::String(s) => vec![s.clone()],
        serde_yaml::Value::Sequence(seq) => {
            seq.iter().filter_map(|x| x.as_str().map(String::from)).collect()
        }
        _ => vec![],
    }
}

// ── Custom fields (GH #39) ─────────────────────────────────────────────────────

/// Render a single YAML *scalar* (string/number/bool/null) as its plain string
/// form. Non-scalars fall back to `serde_yaml`'s compact representation (used
/// as a defensive default — well-shaped custom fields are scalars or lists
/// thereof, but this is also reused for `evidence:`, which may legitimately
/// carry a `ref:`/`path:`/`rationale:` mapping entry). Callers print this
/// inline in a `|`-delimited markdown table cell, so the fallback's multi-line
/// YAML dump is collapsed onto one line — a raw embedded newline would break
/// the table row.
fn yaml_scalar_string(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::Null => "null".to_string(),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        serde_yaml::Value::String(s) => s.clone(),
        other => serde_yaml::to_string(other)
            .unwrap_or_default()
            .trim()
            .replace('\n', "; "),
    }
}

/// Render a custom-field value for display: scalars inline, lists comma-joined.
fn custom_field_display(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::Sequence(items) => items
            .iter()
            .map(yaml_scalar_string)
            .collect::<Vec<_>>()
            .join(", "),
        other => yaml_scalar_string(other),
    }
}

/// A parsed `--where` predicate over the `custom.<key>` namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomWhere {
    /// `custom.<key>` — the field is present (any value).
    Present { key: String },
    /// `custom.<key>=<val>` — scalar equals val, or any list element equals val.
    Eq { key: String, val: String },
    /// `custom.<key>=~<pat>` — regex (or substring fallback) match on the value's
    /// string form (scalar string, or the comma-joined list form).
    Regex { key: String, pat: String },
    /// `custom.<key>~=<val>` — list membership: the list contains val (also true
    /// when a scalar field equals val).
    Member { key: String, val: String },
    /// `meta.<Def>[.<key>]…` — a stereotype application and its tagged values
    /// (REQ-TRS-META-020). `key: None` asks whether the stereotype is applied.
    Meta { def: String, key: Option<String>, op: MetaOp },
    /// `custom.<key><|<=|>|>=<value>` on a field a declared project element type declares as a
    /// number, integer, date or date-time (ADR-SYS-USERTYPE-001): compared by value, a number in
    /// the field's unit (`20`, `"2 h"`), a date as `YYYY-MM-DD`.
    Cmp { key: String, op: &'static str, val: String },
}

/// The test of a `meta.` predicate against a tagged value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaOp {
    /// No operator: the value (or, with no key, the stereotype) is present.
    Present,
    Eq(String),
    Ne(String),
    Regex(String),
    Member(String),
    /// `<`, `<=`, `>`, `>=` against a number (kept as written; validated at parse).
    Cmp(&'static str, String),
}

/// The supported `meta.` forms, quoted in every error for one.
pub const META_WHERE_FORMS: &str = "meta.<Def>.<key>=<value> (exact), meta.<Def>.<key>!=<value>, meta.<Def>.<key>=~<pattern> (regex), \
meta.<Def>.<key>~=<value> (list membership), meta.<Def>.<key><|<=|>|>=<number>, meta.<Def>.<key> (a value is present), \
meta.<Def> (the stereotype is applied)";

fn parse_meta_where(arg: &str, body: &str) -> Result<CustomWhere, String> {
    const OP_CHARS: &[char] = &['=', '~', '!', '<', '>'];
    let (left, rest) = match body.find(OP_CHARS) {
        Some(at) => body.split_at(at),
        None => (body, ""),
    };
    let (def, key) = match left.rsplit_once('.') {
        Some((d, k)) => (d, Some(k)),
        None => (left, None),
    };
    if def.is_empty() || key == Some("") {
        return Err(format!("--where predicate has an empty stereotype or key: '{arg}'; supported: {META_WHERE_FORMS}"));
    }
    let mk = |op: MetaOp| Ok(CustomWhere::Meta { def: def.to_string(), key: key.map(str::to_string), op });
    if rest.is_empty() {
        return mk(MetaOp::Present);
    }
    let op: String = rest.chars().take_while(|c| OP_CHARS.contains(c)).collect();
    // `=` is the only operator that may be followed by an operator character (`=~` is its own).
    let supported = [">=", "<=", "!=", "=~", "~=", ">", "<", "="];
    if !supported.contains(&op.as_str()) {
        return Err(format!("unsupported --where operator '{op}' in '{arg}'; supported: {META_WHERE_FORMS}"));
    }
    if key.is_none() {
        return Err(format!("--where operator '{op}' needs a key (meta.<Def>.<key>): '{arg}'; supported: {META_WHERE_FORMS}"));
    }
    let val = rest[op.len()..].to_string();
    match op.as_str() {
        "=" => mk(MetaOp::Eq(val)),
        "!=" => mk(MetaOp::Ne(val)),
        "=~" => mk(MetaOp::Regex(val)),
        "~=" => mk(MetaOp::Member(val)),
        cmp => {
            if val.trim().parse::<f64>().is_err() {
                return Err(format!("--where operator '{cmp}' needs a number, found '{val}': '{arg}'"));
            }
            let cmp: &'static str = match cmp {
                ">=" => ">=",
                "<=" => "<=",
                ">" => ">",
                _ => "<",
            };
            mk(MetaOp::Cmp(cmp, val))
        }
    }
}

/// The supported `--where` forms, quoted verbatim in every operator error.
pub const WHERE_SUPPORTED_FORMS: &str = "custom.<key>=<value> (exact), custom.<key>=~<pattern> (regex/substring), \
custom.<key>~=<value> (list membership), custom.<key> (presence)";

/// Parse a `--where` argument. Returns `Err(message)` for an unparseable predicate
/// (missing `custom.` prefix, empty key, unsupported operator).
///
/// The key runs up to the first operator character (`=`, `~`, `!`, `<`, `>`); the
/// operator is then matched longest-first: `=~`, `~=`, `=`. Anything else there —
/// `!=`, `==`, a bare `~`, `>`, `<`, `>=`, `<=` — is an **unsupported operator** and
/// an error naming the supported forms (issue #129), never silently folded into the
/// key (which would match nothing). No operator character → the bare presence form.
/// `=~` uses the `regex` crate; an invalid regex pattern falls back to a plain
/// substring test (so any literal pattern still works).
pub fn parse_custom_where(arg: &str) -> Result<CustomWhere, String> {
    if let Some(body) = arg.strip_prefix("meta.") {
        return parse_meta_where(arg, body);
    }
    let body = arg.strip_prefix("custom.").ok_or_else(|| {
        format!("--where predicate must address the `custom.<key>` or `meta.<Def>.<key>` namespace: '{arg}'")
    })?;

    let mk_key = |k: &str| -> Result<String, String> {
        if k.is_empty() {
            Err(format!("--where predicate has an empty custom-field key: '{arg}'"))
        } else {
            Ok(k.to_string())
        }
    };

    const OP_CHARS: &[char] = &['=', '~', '!', '<', '>'];
    let Some(at) = body.find(OP_CHARS) else {
        // Bare presence form.
        return Ok(CustomWhere::Present { key: mk_key(body)? });
    };
    let (k, rest) = body.split_at(at);
    // Longest operators first: `=~` and `~=` before `=`; `==` is rejected rather
    // than read as `=` with a value starting `=`.
    if let Some(pat) = rest.strip_prefix("=~") {
        return Ok(CustomWhere::Regex { key: mk_key(k)?, pat: pat.to_string() });
    }
    if let Some(val) = rest.strip_prefix("~=") {
        return Ok(CustomWhere::Member { key: mk_key(k)?, val: val.to_string() });
    }
    if !rest.starts_with("==") {
        if let Some(val) = rest.strip_prefix('=') {
            return Ok(CustomWhere::Eq { key: mk_key(k)?, val: val.to_string() });
        }
    }
    let op: String = rest.chars().take_while(|c| OP_CHARS.contains(c)).collect();
    // An ordering operator on a field some declared project type makes numeric or a date.
    if let Some(cmp) = [">=", "<=", ">", "<"].into_iter().find(|c| *c == op) {
        if syscribe_model::user_types::is_ordered_field(&syscribe_model::user_types::active(), k) {
            return Ok(CustomWhere::Cmp { key: mk_key(k)?, op: cmp, val: rest[op.len()..].to_string() });
        }
    }
    Err(format!(
        "unsupported --where operator '{op}' in '{arg}'; supported: {WHERE_SUPPORTED_FORMS} \
         (and <, <=, >, >= on a number or date field a project element type declares)"
    ))
}

/// The custom-field key a predicate addresses.
fn custom_where_key(pred: &CustomWhere) -> &str {
    match pred {
        CustomWhere::Present { key }
        | CustomWhere::Eq { key, .. }
        | CustomWhere::Regex { key, .. }
        | CustomWhere::Member { key, .. }
        | CustomWhere::Cmp { key, .. } => key,
        // A `meta.` predicate addresses stereotypes, not custom fields; it never matches here.
        CustomWhere::Meta { .. } => "",
    }
}

/// Evaluate a predicate against a concrete YAML value (the field is present).
fn custom_where_value_matches(value: &serde_yaml::Value, pred: &CustomWhere) -> bool {
    match pred {
        CustomWhere::Meta { .. } | CustomWhere::Cmp { .. } => false,
        CustomWhere::Present { .. } => true,
        CustomWhere::Eq { val, .. } => match value {
            serde_yaml::Value::Sequence(items) => {
                items.iter().any(|x| &yaml_scalar_string(x) == val)
            }
            other => &yaml_scalar_string(other) == val,
        },
        CustomWhere::Regex { pat, .. } => {
            let hay = custom_field_display(value);
            match regex::Regex::new(pat) {
                Ok(re) => re.is_match(&hay),
                // Invalid regex → substring fallback so literal patterns still work.
                Err(_) => hay.contains(pat),
            }
        }
        CustomWhere::Member { val, .. } => match value {
            serde_yaml::Value::Sequence(items) => {
                items.iter().any(|x| &yaml_scalar_string(x) == val)
            }
            // A scalar field "contains" val iff it equals val.
            other => &yaml_scalar_string(other) == val,
        },
    }
}

thread_local! {
    /// The resolver last built for a model slice, keyed by its address and length, so a filter that
    /// tests every element builds it once (a `meta.` predicate needs it to resolve definitions).
    static META_RESOLVER: std::cell::RefCell<Option<(usize, usize, Resolver)>> = const { std::cell::RefCell::new(None) };
}

fn with_resolver<T>(elements: &[RawElement], f: impl FnOnce(&Resolver) -> T) -> T {
    META_RESOLVER.with(|c| {
        let mut c = c.borrow_mut();
        let key = (elements.as_ptr() as usize, elements.len());
        if !matches!(&*c, Some((p, n, _)) if (*p, *n) == key) {
            *c = Some((key.0, key.1, Resolver::new(elements)));
        }
        f(&c.as_ref().unwrap().2)
    })
}

fn yaml_number(v: &serde_yaml::Value) -> Option<f64> {
    match v {
        serde_yaml::Value::Number(n) => n.as_f64(),
        serde_yaml::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Whether `elem` satisfies a `meta.` predicate: it applies the stereotype and (when a key is
/// named) a tagged value — written or defaulted — passes the test. An element without the
/// stereotype or the value never matches, `!=` included.
fn meta_where_matches(elements: &[RawElement], elem: &RawElement, def: &str, key: &Option<String>, op: &MetaOp) -> bool {
    with_resolver(elements, |resolver| {
        let apps = syscribe_model::tagged_values::effective_applications(elements, resolver, elem);
        let wanted: Vec<_> = apps
            .iter()
            .filter(|a| a.lineage.iter().any(|q| q == def || (!def.contains("::") && q.rsplit("::").next() == Some(def))))
            .collect();
        let Some(key) = key else { return !wanted.is_empty() };
        let values: Vec<&serde_yaml::Value> = wanted
            .iter()
            .flat_map(|a| a.values.iter().filter(|(k, _)| k == key).flat_map(|(_, v)| syscribe_model::tagged_values::values_of(v)))
            .collect();
        let any = |f: &dyn Fn(&serde_yaml::Value) -> bool| values.iter().any(|v| f(v));
        match op {
            MetaOp::Present => !values.is_empty(),
            MetaOp::Eq(x) | MetaOp::Member(x) => any(&|v| &yaml_scalar_string(v) == x),
            MetaOp::Ne(x) => !values.is_empty() && !any(&|v| &yaml_scalar_string(v) == x),
            MetaOp::Regex(pat) => any(&|v| {
                let hay = yaml_scalar_string(v);
                regex::Regex::new(pat).map(|re| re.is_match(&hay)).unwrap_or_else(|_| hay.contains(pat.as_str()))
            }),
            MetaOp::Cmp(c, rhs) => {
                let rhs: f64 = rhs.trim().parse().unwrap_or(f64::NAN);
                any(&|v| {
                    yaml_number(v).is_some_and(|n| match *c {
                        ">=" => n >= rhs,
                        "<=" => n <= rhs,
                        ">" => n > rhs,
                        _ => n < rhs,
                    })
                })
            }
        }
    })
}

/// A `--where` predicate against an element of `elements`: `custom.` predicates test its custom
/// fields, `meta.` predicates its stereotype applications (REQ-TRS-META-020). With `extra`, a
/// `custom.` predicate also consults unknown top-level keys (see [`custom_or_extra_matches`]).
pub fn where_matches(elements: &[RawElement], elem: &RawElement, pred: &CustomWhere, extra: bool) -> bool {
    match pred {
        CustomWhere::Meta { def, key, op } => meta_where_matches(elements, elem, def, key, op),
        _ if extra => custom_or_extra_matches(elem, pred),
        _ => custom_field_matches(elem, pred),
    }
}

/// The elements among `candidates` that satisfy a `--deny-meta` / `[gates] deny_meta` condition
/// (`Def.key=value`, any `meta.` form without its prefix), as `(condition, qualified name)`
/// (REQ-TRS-META-051). `all` is the whole model, which definitions resolve in.
pub fn meta_gate_hits<'a>(
    all: &[RawElement],
    candidates: impl Iterator<Item = &'a RawElement>,
    conditions: &[String],
) -> Result<Vec<(String, String)>, String> {
    let preds: Vec<(String, CustomWhere)> = conditions
        .iter()
        .map(|c| parse_custom_where(&format!("meta.{c}")).map(|p| (c.clone(), p)).map_err(|e| format!("deny-meta '{c}': {e}")))
        .collect::<Result<_, _>>()?;
    let mut hits = Vec::new();
    for e in candidates.filter(|e| !e.file_path.starts_with(syscribe_model::tagged_values::BUILTIN_PREFIX)) {
        for (c, p) in &preds {
            if where_matches(all, e, p, false) {
                hits.push((c.clone(), e.qualified_name.clone()));
            }
        }
    }
    hits.sort();
    Ok(hits)
}

/// True when `elem`'s `custom_fields` satisfy the predicate. An element without the
/// named field never matches (including the presence form).
pub fn custom_field_matches(elem: &RawElement, pred: &CustomWhere) -> bool {
    // An element of a declared project type: the declared field's value, its default and a
    // former key included, compared by value for an ordering operator (ADR-SYS-USERTYPE-001 D6).
    if let Some(syscribe_model::element::ElementType::User(r)) = &elem.frontmatter.element_type {
        use syscribe_model::user_types as ut;
        let reg = ut::active();
        if let Some(decl) = reg.get(r.name()) {
            let key = custom_where_key(pred);
            if let Some(f) = decl.field(key) {
                if let CustomWhere::Cmp { op, val, .. } = pred {
                    let Some(have) = ut::typed_value(elem, decl, key) else { return false };
                    let ord = match have {
                        ut::Typed::Num(n) => match ut::number_in_unit(f, &serde_yaml::Value::String(val.trim().to_string())) {
                            Ok(want) => n.partial_cmp(&want),
                            Err(_) => None,
                        },
                        ut::Typed::Date(d) => Some(d.as_str().cmp(val.trim())),
                    };
                    return ord.is_some_and(|o| match *op {
                        ">=" => o.is_ge(),
                        "<=" => o.is_le(),
                        ">" => o.is_gt(),
                        _ => o.is_lt(),
                    });
                }
                return match ut::effective_value(&elem.frontmatter, decl, f) {
                    Some((v, _)) => custom_where_value_matches(v, pred),
                    None => false,
                };
            }
        }
    }
    if matches!(pred, CustomWhere::Cmp { .. }) {
        return false;
    }
    match elem.frontmatter.custom_fields.get(custom_where_key(pred)) {
        Some(value) => custom_where_value_matches(value, pred),
        None => false,
    }
}

/// Like [`custom_field_matches`] but also consults the top-level `extra` catch-all
/// (unknown frontmatter keys), so a predicate over a plain top-level key such as
/// `custom.customKey=keepme` matches. Used by the MCP `search` tool's `where`
/// filter; the CLI keeps the stricter `custom_fields`-only [`custom_field_matches`].
pub fn custom_or_extra_matches(elem: &RawElement, pred: &CustomWhere) -> bool {
    let key = custom_where_key(pred);
    if let Some(value) = elem.frontmatter.custom_fields.get(key) {
        return custom_where_value_matches(value, pred);
    }
    if let Some(value) = elem.frontmatter.extra.get(key) {
        return custom_where_value_matches(value, pred);
    }
    false
}

fn doc_excerpt(doc: &str, max: usize) -> String {
    let trimmed = doc.trim();
    if trimmed.len() <= max {
        trimmed.replace('\n', " ")
    } else {
        let cut = trimmed.char_indices().nth(max).map(|(i, _)| i).unwrap_or(max);
        format!("{}…", trimmed[..cut].replace('\n', " "))
    }
}

pub(crate) fn gherkin_count(doc: &str) -> usize {
    doc.lines()
        .filter(|l| {
            let t = l.trim();
            t.starts_with("Scenario:") || t.starts_with("Scenario Outline:")
        })
        .count()
}

/// Resolve by exact qname, then exact stable ID, then fuzzy best-match.
fn resolve<'a>(elements: &'a [RawElement], resolver: &Resolver, key: &str) -> Option<&'a RawElement> {
    if let Some(e) = resolver.get(elements, key).or_else(|| resolver.get_by_id(elements, key)) {
        return Some(e);
    }
    // Fuzzy fallback: pick the single highest-scoring candidate.
    let mut best_score = 0u32;
    let mut best: Option<&RawElement> = None;
    let mut ambiguous = false;
    for elem in elements {
        let s = fuzzy_score(elem, key);
        if s > best_score {
            best_score = s;
            best = Some(elem);
            ambiguous = false;
        } else if s == best_score && s > 0 {
            ambiguous = true;
        }
    }
    if best_score == 0 {
        return None;
    }
    if ambiguous {
        eprintln!("Ambiguous match for `{key}` — use `find` to see all candidates.");
        return None;
    }
    let matched = best.unwrap();
    eprintln!("(matched: {})", matched.qualified_name);
    Some(matched)
}

// ── Namespace tree helpers ────────────────────────────────────────────────────

/// Direct namespace children of `parent_qname` (exactly one more `::` segment).
fn ns_children<'a>(elements: &'a [RawElement], parent_qname: &str) -> Vec<&'a RawElement> {
    let prefix = if parent_qname.is_empty() {
        String::new()
    } else {
        format!("{}::", parent_qname)
    };
    let mut children: Vec<&RawElement> = elements
        .iter()
        .filter(|e| {
            if e.qualified_name.is_empty() {
                return false; // root _index.md — not a tree node
            }
            if prefix.is_empty() {
                !e.qualified_name.contains("::")
            } else {
                e.qualified_name.starts_with(&prefix)
                    && !e.qualified_name[prefix.len()..].contains("::")
            }
        })
        .collect();
    children.sort_by_key(|e| e.qualified_name.as_str());
    children
}

// ── Fuzzy search ──────────────────────────────────────────────────────────────

/// Tiered fuzzy score: 0 = no match, higher = better.
pub fn fuzzy_score(elem: &RawElement, pattern: &str) -> u32 {
    let qn = &elem.qualified_name;
    let pat_lc = pattern.to_lowercase();
    let qn_lc = qn.to_lowercase();

    // Stable ID exact
    if let Some(id) = &elem.frontmatter.id {
        if id == pattern { return 100; }
        if id.to_lowercase() == pat_lc { return 92; }
        if id.to_lowercase().contains(&pat_lc) { return 55; }
    }
    // qname exact
    if qn == pattern { return 100; }
    if qn_lc == pat_lc { return 90; }
    // Last segment exact
    if qn.split("::").last().map(|s| s.to_lowercase()) == Some(pat_lc.clone()) {
        return 82;
    }
    // name field exact
    if let Some(nm) = &elem.frontmatter.name {
        if nm.to_lowercase() == pat_lc { return 80; }
    }
    // qname contains
    if qn_lc.contains(&pat_lc) { return 65; }
    // name contains
    if let Some(nm) = &elem.frontmatter.name {
        if nm.to_lowercase().contains(&pat_lc) { return 48; }
    }
    // Any segment starts-with
    if qn.split("::").any(|seg| seg.to_lowercase().starts_with(&pat_lc)) {
        return 35;
    }
    // Doc body (first ~2000 bytes). Round the cap down to a UTF-8 char
    // boundary so a multi-byte character straddling byte 2000 does not panic.
    let mut cap = elem.doc.len().min(2000);
    while cap > 0 && !elem.doc.is_char_boundary(cap) {
        cap -= 1;
    }
    let doc_slice = &elem.doc[..cap];
    if doc_slice.to_lowercase().contains(&pat_lc) { return 15; }
    // An imported element's local notes (its overlay body, ADR-SYS-OVERLAY-001).
    if syscribe_model::overlay::local_notes(elem).is_some_and(|n| n.to_lowercase().contains(&pat_lc)) {
        return 15;
    }

    0
}

// ── Reverse-reference collection ──────────────────────────────────────────────

pub(crate) use syscribe_model::outbound::{builtin_outbound_refs, custom_outbound_refs, outbound_refs};

/// Label for an inbound custom link of type `key`: the declared `inverse`, else
/// `<key> (inbound)` (REQ-TRS-LINKTYPE-009).
fn custom_inbound_label(key: &str) -> String {
    match syscribe_model::link_types::active().get(key) {
        Some(decl) => decl.inbound_label(),
        None => format!("{key} (inbound)"),
    }
}

/// REQ-TRS-LINKTYPE-006 — ` (via <type>)` when `source` reaches `target` along
/// `base` only through a `coverage = true` user-defined link extending it; empty
/// otherwise (so output is unchanged for models without such links).
fn via_suffix(
    elements: &[RawElement],
    resolver: &Resolver,
    source: &RawElement,
    base: syscribe_model::link_types::BaseLink,
    target: &RawElement,
) -> String {
    let reg = syscribe_model::link_types::active();
    let via = syscribe_model::link_types::via_extension(elements, resolver, &reg, source, base, target)
        .map(|n| format!(" (via {n})"))
        .unwrap_or_default();
    format!("{via}{}", review_suffix(elements, resolver, &reg, source, target))
}

/// ` [unreviewed]` / ` [rejected]` when no link from `source` to `target` is trusted without a person's review
/// (REQ-TRS-EVCODE-006); empty for every other link, so output is unchanged for a model without provenance.
fn review_suffix(
    elements: &[RawElement],
    resolver: &Resolver,
    reg: &syscribe_model::link_types::LinkTypeRegistry,
    source: &RawElement,
    target: &RawElement,
) -> String {
    use syscribe_model::link_provenance as lp;
    if source.frontmatter.link_provenance.is_none() && !elements.iter().any(|e| e.frontmatter.element_link_provenance.is_some()) {
        return String::new();
    }
    // A review by an agent is W331 in `validate`; here the policy is not at hand, and the claim is shown as made.
    let states: Vec<lp::State> = lp::links_of(elements, resolver, source, reg, &[])
        .into_iter()
        .filter(|l| l.target.is_some_and(|t| t.qualified_name == target.qualified_name))
        .map(|l| l.state)
        .collect();
    match states.iter().max() {
        Some(s @ (lp::State::Rejected | lp::State::Unreviewed)) => format!(" [{}]", s.name()),
        _ => String::new(),
    }
}

// ── cmd: show ─────────────────────────────────────────────────────────────────

/// `show <TestCase>` with `[results] transfer` on (ADR-SYS-EVXFER-001): its records' verdict in each Configuration
/// that has one, direct or transferred — `CONF-A: pass · CONF-B: pass (transferred from CONF-A)`. `None` with transfer
/// off or no per-Configuration records.
fn transfer_results_cell(elements: &[RawElement], config: &syscribe_model::config::ValidateConfig, tc: &RawElement) -> Option<String> {
    use syscribe_model::results::verdict_name;
    let results = config.results.as_ref().filter(|r| config.transfer.on() && syscribe_model::evidence_transfer::needs_config_views(r, &config.transfer))?;
    let id = syscribe_model::result_join::canonical(tc);
    let xfer = syscribe_model::evidence_transfer::Transfer::new(elements, &config.transfer);
    let mut cells = Vec::new();
    for cfg in elements.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::Configuration))) {
        let cid = syscribe_model::result_join::canonical(cfg);
        let view = xfer.effective_for_config(results, &cid);
        let worst = view.records.iter().filter(|r| r.test_case == id).map(|r| r.verdict).reduce(syscribe_model::result_records::worst);
        let note = view.transfers.get(&id);
        // A global pass withheld from this Configuration (ADR-SYS-EVXFER-002) is shown, never counted.
        if let Some(w) = view.withheld.get(&id) {
            match worst {
                Some(v) => cells.push(format!("{cid}: {} ({})", verdict_name(v), w.suffix())),
                None => cells.push(format!("{cid}: — ({})", w.suffix())),
            }
            continue;
        }
        match (worst, note) {
            (Some(v), Some(n)) if n.rests_on_transfer() => cells.push(format!("{cid}: {} ({})", verdict_name(v), n.suffix())),
            (Some(v), Some(n)) if !n.uncredited.is_empty() => cells.push(format!("{cid}: {} ({})", verdict_name(v), n.suffix())),
            (Some(v), _) => cells.push(format!("{cid}: {}", verdict_name(v))),
            (None, Some(n)) => cells.push(format!("{cid}: — ({})", n.suffix())),
            (None, None) => {}
        }
    }
    (!cells.is_empty()).then(|| cells.join(" · "))
}

/// The bindings of the entries of `qname` in stored Configuration `config`, read on the base model `full` (GH #612);
/// empty for an ad-hoc selection or an element with no variant-dependent entry.
pub fn entry_bindings(full: &[RawElement], config: &str, qname: &str) -> Vec<syscribe_model::entry_binding::EntryBinding> {
    let (Some(ci), Some(base)) = (syscribe_model::entry_binding::config_index(full, config), full.iter().find(|e| e.qualified_name == qname)) else {
        return Vec::new();
    };
    if !syscribe_model::entry_binding::is_variant_dependent(base) {
        return Vec::new();
    }
    syscribe_model::entry_binding::derive(full, &Resolver::new(full), base, ci)
}

/// `show --json [--config C]` (GH #612, REQ-TRS-BT-044 #json): the element as MCP `get_element` with `detail` returns
/// it (`doc` the base file's), with `config` and `entryBindings` under `--config`. Published as the `show` contract
/// (`schemaVersion`).
pub fn show_json(elements: &[RawElement], resolver: &Resolver, full: &[RawElement], key: &str, config: Option<&str>) {
    let Some(elem) = resolve(elements, resolver, key) else {
        eprintln!("Element not found: {key}");
        std::process::exit(1);
    };
    let mut v = crate::mcp::util::elem_detail(elem);
    // A published contract (`syscribe schema show`, crates/syscribe/schemas/show.schema.json).
    v["schemaVersion"] = serde_json::Value::String("1.0".into());
    if let Some(base) = full.iter().find(|e| e.qualified_name == elem.qualified_name) {
        v["doc"] = serde_json::Value::String(base.doc.clone());
    }
    // A Configuration's effective selection with the source of each entry (ADR-SYS-CFGVAL-002):
    // own, inherited, abstract, implied (by a selected child) or mandatory.
    if elem.frontmatter.element_type.as_ref() == Some(&ElementType::Configuration) {
        if let Some(idx) = full.iter().position(|e| e.qualified_name == elem.qualified_name) {
            let p = syscribe_model::provenance::provenance(full, idx);
            v["featureSelections"] = syscribe_model::provenance::to_json(&p)["selections"].clone();
        }
    }
    if let Some(c) = config {
        v["config"] = serde_json::Value::String(c.to_string());
        let bs = entry_bindings(full, c, &elem.qualified_name);
        if !bs.is_empty() {
            v["entryBindings"] = serde_json::json!(bs.iter().map(|b| b.to_json()).collect::<Vec<_>>());
        }
    }
    // GH #616 (REQ-TRS-BT-049 #show): the realisation stage and what it consumes, read on the base model; under
    // `--config`, what that Configuration leaves late. Omitted for an element that is not a consumer.
    let cfg_idx = config.and_then(|c| syscribe_model::entry_binding::config_index(full, c));
    if let Some(r) = syscribe_model::realisation::realisation_of(full, &elem.qualified_name, cfg_idx) {
        v["realisation"] = r.to_json();
    }
    // ADR-SYS-FEATLIFE-001 decision 6: a feature's status, replacement and selecting Configurations
    // by status. Omitted for an active feature.
    if let Some(mut l) = feature_lifecycle_json(full, elem) {
        l["selectedBy"] = serde_json::json!(syscribe_model::feature_lifecycle::selected_by(full, &elem.qualified_name));
        v["lifecycle"] = l;
    }
    println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
}

pub fn cmd_show(
    elements: &[RawElement],
    resolver: &Resolver,
    val: &ValidationResult,
    config: &syscribe_model::config::ValidateConfig,
    key: &str,
    show_related: bool,
    lens: Option<(&str, &[RawElement])>,
) {
    let Some(elem) = resolve(elements, resolver, key) else {
        eprintln!("Element not found: {key}");
        eprintln!("Tip: use `find` to search by partial name.");
        std::process::exit(1);
    };
    let fm = &elem.frontmatter;
    // GH #612 (REQ-TRS-BT-044 #show): under `--config` the binding each variant-dependent entry derives (read on the
    // base model); without it, the windows of what the entries depend on.
    let bindings = lens.map(|(c, full)| entry_bindings(full, c, &elem.qualified_name)).unwrap_or_default();
    let windows = if lens.is_none() { syscribe_model::entry_binding::feature_windows(elements) } else { Default::default() };
    let type_str = tl(fm.element_type.as_ref());

    println!("# {}", elem.qualified_name);
    println!();
    println!("| Field | Value |");
    println!("|---|---|");
    println!("| **type** | {} |", type_str);
    println!("| **file** | {} |", elem.file_path);
    // The hash to pass to a writing command's `--expect-hash` so an edit fails if the file changed since this read.
    // For an overlaid imported element it covers the base and the overlay (REQ-TRS-OVERLAY-008).
    if let Some(h) = syscribe_model::overlay::content_hash(elem) {
        println!("| **contentHash** | {} |", h);
    }
    // `show --config` (GH #601, REQ-TRS-VARVAL-005 #show): the fields below are the projected ones.
    if let Some((c, _)) = lens {
        println!("| **config** | {c} — the element as projected onto it (gated entries reduced, bound values substituted); contentHash is the base file's |");
    }
    // An imported element (ADR-SYS-OVERLAY-001 point 8, REQ-TRS-OVERLAY-009): its source, its overlay and
    // where each field came from. Nothing is added for a native element.
    let imported = elem.imported.as_deref();
    if let Some(info) = imported {
        let origin: Vec<String> = info.origin_pairs().into_iter().map(|(k, v)| format!("{k}: {v}")).collect();
        let from = if origin.is_empty() { info.label.clone() } else { format!("{} ({})", info.label, origin.join(", ")) };
        println!("| **importedFrom** | {} |", from.replace('|', "\\|"));
        match (info.overlay.as_ref(), info.overlay_state()) {
            (Some(ov), Some(syscribe_model::overlay::OverlayState::Stale)) => println!(
                "| **overlay** | {} — stale: the base changed since its baseHash; review it, then `syscribe overlay accept {}` |",
                ov.path,
                syscribe_model::overlay::overlay_target_ref(elem)
            ),
            (Some(ov), Some(state)) => println!("| **overlay** | {} ({state}) |", ov.path),
            _ => println!("| **overlay** | (none) |"),
        }
        println!("| **fieldOrigin** | {} |", info.field_origins_text());
    }
    if let Some(ref id) = fm.id { println!("| **id** | {} |", id); }
    if let Some(ref t) = fm.title { println!("| **title** | {} |", t); }
    if let Some(ref s) = fm.status {
        match imported.and_then(|i| i.field_origins.get("status")) {
            Some(o) => println!("| **status** | {} ({}) |", s, o.as_str()),
            None => println!("| **status** | {} |", s),
        }
    }
    // Applied stereotypes (MetadataDef applications, REQ-TRS-META-001) as «Name» banners.
    {
        let apps = syscribe_model::tagged_values::effective_applications(elements, resolver, elem);
        if !apps.is_empty() {
            let parts: Vec<String> = apps
                .iter()
                .map(|a| {
                    let nm = a.def.rsplit("::").next().unwrap_or(&a.def);
                    let derived = if a.derived { " (derived)" } else { "" };
                    if a.values.is_empty() {
                        format!("«{}»{}", nm, derived)
                    } else {
                        let vs: Vec<String> = a
                            .values
                            .iter()
                            .map(|(k, v)| {
                                let mark = if a.defaulted.contains(k) { " (default)" } else { "" };
                                format!("{}={}{}", k, custom_field_display(v), mark)
                            })
                            .collect();
                        format!("«{}» {}{}", nm, vs.join(", "), derived)
                    }
                })
                .collect();
            println!("| **stereotypes** | {} |", parts.join(", "));
        }
    }
    if let Some(ref refs) = fm.ext_ref { println!("| **extRef** | {} |", refs.join(", ")); }
    // §3.10: the locale of the element's own body, and any locale variants attached.
    if let Some(ref loc) = fm.locale { println!("| **locale** | {} |", loc); }
    if !elem.locale_docs.is_empty() {
        let locs: Vec<&str> = elem.locale_docs.keys().map(String::as_str).collect();
        println!("| **localeDocs** | {} |", locs.join(", "));
    }
    if !elem.about_notes.is_empty() {
        println!("| **notes** | {} |", elem.about_notes.len());
    }
    if fm.is_abstract == Some(true) { println!("| **abstract** | true |"); }
    if let Some(ref d) = fm.domain { println!("| **domain** | {} |", d); }
    if let Some(ref rk) = fm.requirement_kind { println!("| **requirementKind** | {} |", rk); }
    if let Some(ref rd) = fm.req_domain { println!("| **reqDomain** | {} |", rd); }
    if let Some(sil) = fm.sil_level { println!("| **SIL** | {} |", sil); }
    if let Some(ref asil) = fm.asil_level { println!("| **ASIL** | {} |", asil); }
    if let Some(ref df) = fm.decomposed_from { println!("| **decomposedFrom** | {} |", df); }
    if let Some(ref dal) = fm.dal_level { println!("| **DAL** | {} |", dal); }
    if let Some(ref vm) = fm.verification_method { println!("| **verificationMethod** | {} |", vm); }
    // REQ-TRS-BUD-007: the budget checks and what the roll-up says of them.
    if let Some(rb) = crate::budgetcmd::requirement_budget(elements, resolver, config.model_root.as_deref(), elem) {
        let checks = rb.checks.iter().map(|c| c.describe()).collect::<Vec<_>>().join("; ");
        println!("| **budgetChecks** | {}{}{} |", checks, if checks.is_empty() { "" } else { " — " }, rb.verdict_text());
    }
    if let Some(ref tl_) = fm.test_level { println!("| **testLevel** | {} |", tl_); }
    // ADR-SYS-EVXFER-001: `transferable: false` and, with `[results] transfer` on, the TestCase's recorded verdict per
    // Configuration, a transferred one marked with its source.
    if matches!(fm.element_type, Some(ElementType::TestCase)) {
        if let Ok(Some(b)) = syscribe_model::evidence_transfer::transferable(elem) {
            println!("| **transferable** | {b} |");
        }
        if let Some(cell) = transfer_results_cell(elements, config, elem) {
            println!("| **results by configuration** | {cell} |");
        }
    }
    if let Some(ref ct) = fm.coverage_target { println!("| **coverageTarget** | {} |", ct); }
    if let Some(ref mul) = fm.multiplicity { println!("| **multiplicity** | {} |", mul); }
    if let Some(ref dir) = fm.direction { println!("| **direction** | {} |", dir); }
    if let Some(ref s) = fm.breakdown_adr { println!("| **breakdownAdr** | {} |", s); }
    // ADR decision metadata (§8.17.1, REQ-TRS-ADR-001 / GH #159).
    if matches!(fm.element_type, Some(ElementType::ADR)) {
        if let Some(ref d) = fm.date { println!("| **date** | {} |", d); }
        if let Some(ref ds) = fm.deciders { if !ds.is_empty() { println!("| **deciders** | {} |", ds.join(", ")); } }
        // Supersession (GH #232): the stored direction and the computed reverse.
        if let Some(s) = fm.supersedes.as_ref().filter(|v| !v.is_empty()) {
            println!("| **supersedes** | {} |", s.join(", "));
        }
        let by: Vec<String> = elements
            .iter()
            .filter(|o| matches!(o.frontmatter.element_type, Some(ElementType::ADR)))
            .filter(|o| {
                // Same resolution as validation (`resolve_ref`: id, qualified name or name).
                o.frontmatter
                    .supersedes
                    .iter()
                    .flatten()
                    .any(|t| resolver.resolve_ref(elements, t).is_some_and(|x| std::ptr::eq(x, elem)))
            })
            .map(|o| o.frontmatter.id.clone().unwrap_or_else(|| o.qualified_name.clone()))
            .collect();
        if !by.is_empty() {
            println!("| **supersededBy** | {} |", by.join(", "));
        }
    }
    // PlanningItem (ADR-SYS-PLANITEM-001): itemType/parent/achieves/blockedBy
    // were previously absent from `show`'s field dump entirely (evidence: and
    // status: were already generic; these were not).
    if let Some(ref it) = fm.item_type { println!("| **itemType** | {} |", it); }
    // GH #622 (REQ-TRS-PLANITEM-014): own and effective priority, and what raised it.
    if fm.element_type == Some(ElementType::PlanningItem) {
        match syscribe_model::priority::own(elem) {
            Ok(Some(l)) => println!("| **priority** | {} |", l.name()),
            Ok(None) => println!("| **priority** | medium (not set) |"),
            Err(raw) => println!("| **priority** | {} (not a priority, E729; ranks as medium) |", raw.replace('|', "\\|")),
        }
        let p = syscribe_model::priority::compute_with(elements, resolver).of(elem);
        match (&p.raised_by, &p.raised_via) {
            (Some(by), Some(via)) => println!("| **effectivePriority** | {} (raised by {by} via {}) |", p.effective.name(), via.join(", ")),
            _ => println!("| **effectivePriority** | {} |", p.effective.name()),
        }
    }
    if let Some(ref p) = fm.parent { println!("| **parent** | {} |", p); }
    if let Some(ref ach) = fm.achieves { if !ach.is_empty() { println!("| **achieves** | {} |", ach.join(", ")); } }
    if let Some(ref bs) = fm.blocked_by { if !bs.is_empty() { println!("| **blockedBy** | {} |", bs.join(", ")); } }
    if let Some(ref who) = fm.assigned_to {
        match config.users.get(who) {
            Some(display_name) => println!("| **assignedTo** | {} ({}) |", who, display_name),
            None => println!("| **assignedTo** | {} |", who),
        }
    }
    // claimedBy/claimedAt (issue #115): advisory claim markers for concurrent
    // multi-agent work, written/cleared by `syscribe claim`/`syscribe release`.
    if let Some(ref who) = fm.claimed_by { println!("| **claimedBy** | {} |", who); }
    if let Some(ref at) = fm.claimed_at {
        // GH #485: say when the lease has run out, so nobody mistakes it for a live claim.
        match syscribe_model::claim_lease::claim(elem, config.claim_ttl(), syscribe_model::claim_lease::now()) {
            Some(c) if c.is_expired() => println!(
                "| **claimedAt** | {} (expired: older than [agents] claim_ttl {}; `claim` takes it over) |",
                at,
                syscribe_model::claim_lease::format_ttl(config.claim_ttl())
            ),
            _ => println!("| **claimedAt** | {} |", at),
        }
    }
    // Inline questions (GH #436): one row each, so an open decision is visible without opening the file.
    for q in syscribe_model::questions::parse(elem).0 {
        let mut cell = q.text.replace('|', "\\|");
        if let Some(r) = &q.recommended { cell.push_str(&format!(" — recommended: {}", r.replace('|', "\\|"))); }
        if let Some(a) = &q.answer { cell.push_str(&format!(" — answer: {}", a.replace('|', "\\|"))); }
        println!("| **{} ({})** | {} |", q.id, q.status, cell);
    }
    if let Some(ref g) = fm.derived_from_cybersecurity_goal { println!("| **derivedFromCybersecurityGoal** | {} |", g.join(", ")); }
    if let Some(ref g) = fm.derived_from_safety_goal { println!("| **derivedFromSafetyGoal** | {} |", g); }
    if let Some(ref at) = fm.argument_type { println!("| **argumentType** | {} |", at); }
    if let Some(ref ss) = fm.supports { if !ss.is_empty() { println!("| **supports** | {} |", ss.join(", ")); } }
    // Acceptance criteria (GH #624, REQ-TRS-PLANITEM-019 #show): one row each with its state and the evidence
    // naming it, then the evidence that names no criterion.
    let acceptance = if fm.element_type == Some(ElementType::PlanningItem) {
        syscribe_model::acceptance::evaluate_with_config(elem, elements, resolver, config)
    } else {
        Vec::new()
    };
    for x in &acceptance {
        let mut cell = x.criterion.text.replace('|', "\\|");
        match x.state {
            syscribe_model::acceptance::State::Met => {}
            syscribe_model::acceptance::State::Waived => cell.push_str(&format!(" — waived: {}", x.waivers().join("; ").replace('|', "\\|"))),
            syscribe_model::acceptance::State::Unmet => cell.push_str(&format!(" — {}", x.why_unmet().replace('|', "\\|"))),
        }
        if !x.entries.is_empty() {
            cell.push_str(&format!(" — evidence: {}", x.entries.iter().map(|(l, _)| l.replace('|', "\\|")).collect::<Vec<_>>().join(", ")));
        }
        println!("| **{} ({})** | {} |", x.criterion.id, x.state.name(), cell);
    }
    if !acceptance.is_empty() {
        let rest: Vec<String> = fm
            .evidence
            .iter()
            .flatten()
            .filter(|v| syscribe_model::acceptance::entry_criteria(v).map(|c| c.is_empty()).unwrap_or(false))
            .map(yaml_scalar_string)
            .collect();
        if !rest.is_empty() {
            println!("| **evidence (no criterion)** | {} |", rest.join(", "));
        }
    } else if let Some(ref ev) = fm.evidence {
        // Argument.evidence entries are scalars; PlanningItem.evidence entries
        // are ref:/path:/rationale: mappings — yaml_scalar_string renders both
        // (a mapping falls through to its compact YAML dump).
        if !ev.is_empty() {
            let rendered: Vec<String> = ev.iter().map(yaml_scalar_string).collect();
            println!("| **evidence** | {} |", rendered.join(", "));
        }
    }
    if let Some(ref at) = fm.applies_to { if !at.is_empty() { println!("| **appliesTo** | {} |", at.join(", ")); } }
    // PlantDef (GH #340): the declaration as the engine reads it
    if fm.element_type == Some(syscribe_model::element::ElementType::PlantDef) {
        if let Ok(m) = syscribe_model::plant_def::compile(elem) {
            let vars = |vs: &[syscribe_model::plant_def::PlantVar]| vs.iter().map(|v| if v.dim.0 == [0; 7] { v.name.clone() } else { format!("{} [{}]", v.name, v.dim.human()) }).collect::<Vec<_>>().join(", ");
            for (label, vs) in [("inputs", &m.inputs), ("outputs", &m.outputs), ("states", &m.states)] {
                if !vs.is_empty() { println!("| **{label}** | {} |", vars(vs)); }
            }
        }
        for e in fm.equations.iter().flatten().filter_map(|e| e.as_str()) { println!("| **equation** | `{}` |", e.replace('|', "\\|")); }
        if let Some(ref m) = fm.method { println!("| **method** | {} |", m); }
        if let Some(ref ms) = fm.max_step { println!("| **maxStep** | {} |", serde_yaml::to_string(ms).unwrap_or_default().trim()); }
    }
    for (label, list) in [("analyses", &fm.analyses), ("runsOn", &fm.runs_on), ("requiresCapabilities", &fm.requires_capabilities), ("capabilities", &fm.capabilities), ("covers", &fm.covers)] {
        if let Some(l) = list.as_ref().filter(|l| !l.is_empty()) { println!("| **{label}** | {} |", l.join(", ")); }
    }
    for (label, v) in [("diagnosticCoverage", fm.diagnostic_coverage), ("latentDiagnosticCoverage", fm.latent_diagnostic_coverage)] {
        if let Some(v) = v { println!("| **{label}** | {v} |"); }
    }
    for (label, v) in [("environmentKind", &fm.environment_kind), ("calibrationStatus", &fm.calibration_status), ("calibrationDue", &fm.calibration_due), ("reactionTime", &fm.reaction_time)] {
        if let Some(v) = v { println!("| **{label}** | {v} |"); }
    }
    if let Some(sr) = fm.shared_resources.as_ref().filter(|l| !l.is_empty()) { println!("| **sharedResources** | {} |", sr.len()); }
    if let Some(q) = fm.quantities.as_ref().filter(|l| !l.is_empty()) {
        let txt: Vec<String> = q
            .iter()
            .filter_map(|e| e.as_mapping())
            .map(|m| {
                let g = |k: &str| m.get(k).map(|v| v.as_str().map(String::from).unwrap_or_else(|| format!("{v:?}"))).unwrap_or_default();
                let val = m.get("value").map(|v| match v { serde_yaml::Value::Number(n) => n.to_string(), o => format!("{o:?}") }).unwrap_or_default();
                format!("{} {} {}", g("kind"), val, g("unit"))
            })
            .collect();
        println!("| **quantities** | {} |", txt.join("; "));
    }
    if let Some(ref f) = fm.feature_model { println!("| **featureModel** | {} |", f); }
    if let Some(ref aw) = fm.applies_when {
        let aw_str = match aw {
            serde_yaml::Value::String(s) => s.clone(),
            other => yaml_strings(other).join(", "),
        };
        println!("| **appliesWhen** | {} |", aw_str);
    }

    // Supertype / typedBy
    if let Some(ref v) = fm.supertype {
        let ss = yaml_strings(v);
        if !ss.is_empty() { println!("| **supertype** | {} |", ss.join(", ")); }
    }
    if let Some(ref v) = fm.typed_by {
        let ss = yaml_strings(v);
        if !ss.is_empty() { println!("| **typedBy** | {} |", ss.join(", ")); }
    }
    if let Some(ref subs) = fm.subsets {
        if !subs.is_empty() { println!("| **subsets** | {} |", subs.join(", ")); }
    }
    for (label, list) in [("references", &fm.references), ("crosses", &fm.crosses)] {
        if let Some(l) = list.as_ref().filter(|l| !l.is_empty()) {
            println!("| **{label}** | {} |", l.join(", "));
        }
    }
    if let Some(ref df) = fm.derived_from {
        if !df.is_empty() { println!("| **derivedFrom** | {} |", df.join(", ")); }
    }
    if let Some(ref sat) = fm.satisfies {
        if !sat.is_empty() { println!("| **satisfies** | {} |", sat.join(", ")); }
    }
    if let Some(ref ver) = fm.verifies {
        if !ver.is_empty() { println!("| **verifies** | {} |", ver.join(", ")); }
    }
    // User-defined links (REQ-TRS-LINKTYPE-009): one row per link type.
    {
        let mut by_type: Vec<(String, Vec<String>)> = Vec::new();
        for (k, t) in custom_outbound_refs(elem) {
            match by_type.iter_mut().find(|(n, _)| *n == k) {
                Some((_, ts)) => ts.push(t),
                None => by_type.push((k, vec![t])),
            }
        }
        for (k, ts) in by_type {
            println!("| **links.{}** | {} |", k, ts.join(", "));
        }
    }
    if let Some(ref es) = fm.exhibits_states {
        if !es.is_empty() { println!("| **exhibitsStates** | {} |", es.join(", ")); }
    }
    if let Some(ref dk) = fm.diagram_kind { println!("| **diagramKind** | {} |", dk); }
    if let Some(ref sub) = fm.subject { println!("| **subject** | {} |", sub); }

    // ── Tier 4: FTA/FMEA/APA fields ──────────────────────────────────────
    if let Some(ref te) = fm.top_event { println!("| **topEvent** | {} |", te); }
    if let Some(ref tr) = fm.threat_ref { println!("| **threatRef** | {} |", tr); }
    if let Some(ref mt) = fm.mission_time { println!("| **missionTime** | {} |", mt); }
    if let Some(ref gt) = fm.gate_type { println!("| **gateType** | {} |", gt); }
    if let Some(ref inputs) = fm.inputs {
        if !inputs.is_empty() { println!("| **inputs** | {} |", inputs.join(", ")); }
    }
    if let Some(ref ek) = fm.event_kind { println!("| **eventKind** | {} |", ek); }
    if matches!(fm.element_type, Some(ElementType::FaultTreeEvent)) {
        if let Some(ref r) = fm.event_ref { println!("| **ref** | {} |", r); }
    }
    if let Some(fr) = fm.failure_rate { println!("| **failureRate** | {} |", fr); }
    if let Some(p) = fm.probability { println!("| **probability** | {} |", p); }
    if let Some(ref fm_) = fm.failure_mode { println!("| **failureMode** | {} |", fm_); }
    if let Some(ref eff) = fm.effect { println!("| **effect** | {} |", eff); }
    if let Some(ref cau) = fm.cause { println!("| **cause** | {} |", cau); }
    if let Some(s) = fm.fmea_severity { println!("| **fmeaSeverity** | {} |", s); }
    if let Some(o) = fm.occurrence { println!("| **occurrence** | {} |", o); }
    if let Some(d) = fm.detection { println!("| **detection** | {} |", d); }
    if let Some(rpn) = fm.rpn { println!("| **RPN** | {} |", rpn); }
    if let Some(ref ra) = fm.recommended_action { println!("| **recommendedAction** | {} |", ra); }

    // ── Tier 2: HARA fields ───────────────────────────────────────────────
    if let Some(ref s) = fm.severity { println!("| **severity** | {} |", s); }
    if let Some(ref e) = fm.exposure { println!("| **exposure** | {} |", e); }
    if let Some(ref c) = fm.controllability { println!("| **controllability** | {} |", c); }
    if let Some(ref os) = fm.operational_situation { println!("| **operationalSituation** | {} |", os); }
    // IEC 61508 risk graph
    if let Some(ref c) = fm.consequence { println!("| **consequence** | {} |", c); }
    if let Some(ref fe) = fm.freq_exposure { println!("| **freqExposure** | {} |", fe); }
    if let Some(ref av) = fm.avoidance { println!("| **avoidance** | {} |", av); }
    if let Some(ref dr) = fm.demand_rate { println!("| **demandRate** | {} |", dr); }
    // ASIL derived from S/E/C (ISO 26262-3 Table 4); a SafetyGoal shows the
    // highest ASIL over its linked HazardousEvents (GH #215).
    if let (Some(sv), Some(ex), Some(co)) =
        (fm.severity.as_deref(), fm.exposure.as_deref(), fm.controllability.as_deref())
    {
        if let Some(a) = syscribe_model::asil::derive(sv, ex, co) {
            println!("| **derivedASIL** | {} |", a);
        }
    }
    if matches!(fm.element_type, Some(syscribe_model::element::ElementType::SafetyGoal)) {
        let mut best: Option<u8> = None;
        for r in fm.hazardous_events.iter().flatten() {
            if let Some(he) = resolver.resolve_ref(elements, r) {
                let hf = &he.frontmatter;
                if let (Some(sv), Some(ex), Some(co)) =
                    (hf.severity.as_deref(), hf.exposure.as_deref(), hf.controllability.as_deref())
                {
                    if let Some(rk) = syscribe_model::asil::derive(sv, ex, co)
                        .and_then(syscribe_model::asil::rank)
                    {
                        best = Some(best.map_or(rk, |b| b.max(rk)));
                    }
                }
            }
        }
        if let Some(b) = best {
            println!("| **derivedASIL** | {} |", syscribe_model::asil::name(b));
        }
    }
    if let Some(ref ss) = fm.safe_state { println!("| **safeState** | {} |", ss); }
    if let Some(ref ft) = fm.ftti { println!("| **ftti** | {} |", ft); }
    if let Some(ref pl) = fm.pl_level { println!("| **plLevel** | {} |", pl); }
    if let Some(ref hes) = fm.hazardous_events {
        if !hes.is_empty() { println!("| **hazardousEvents** | {} |", hes.join(", ")); }
    }

    // ── Tier 2: TARA fields ───────────────────────────────────────────────
    if let Some(ref ds) = fm.damage_severity { println!("| **damageSeverity** | {} |", ds); }
    if let Some(ref ic) = fm.impact_categories {
        if !ic.is_empty() { println!("| **impactCategories** | {} |", ic.join(", ")); }
    }
    if let Some(ref af) = fm.attack_feasibility { println!("| **attackFeasibility** | {} |", af); }
    if let Some(ref av) = fm.attack_vector { println!("| **attackVector** | {} |", av); }
    if let Some(ref dsc) = fm.damage_scenarios {
        if !dsc.is_empty() { println!("| **damageScenarios** | {} |", dsc.join(", ")); }
    }
    if let Some(ref cl) = fm.cal_level { println!("| **calLevel** | {} |", cl); }
    if let Some(ref sp) = fm.security_property { println!("| **securityProperty** | {} |", sp.join(", ")); }
    if let Some(ref ts) = fm.threat_scenarios {
        if !ts.is_empty() { println!("| **threatScenarios** | {} |", ts.join(", ")); }
    }
    if let Some(ref ct) = fm.control_type { println!("| **controlType** | {} |", ct); }
    if let Some(ref ig) = fm.implements_goals {
        if !ig.is_empty() { println!("| **implementsGoals** | {} |", ig.join(", ")); }
    }
    if let Some(score) = fm.cvss_score { println!("| **cvssScore** | {} |", score); }
    if let Some(ref cve) = fm.cve_id { println!("| **cveId** | {} |", cve); }
    if let Some(ref ae) = fm.affected_elements {
        if !ae.is_empty() { println!("| **affectedElements** | {} |", ae.join(", ")); }
    }
    if let Some(ref mb) = fm.mitigated_by {
        if !mb.is_empty() { println!("| **mitigatedBy** | {} |", mb.join(", ")); }
    }

    // Feature selections (Configuration §9.8) — show the parsed `features:` map so
    // a mis-authored configuration (e.g. legacy `selections:`) is visibly empty.
    if fm.element_type.as_ref() == Some(&ElementType::Configuration) {
        let sel = fm.feature_selections();
        println!();
        println!("## Feature selections");
        println!();
        if sel.is_empty() {
            println!("_(none parsed — selections must be a `features:` map of `<FeatureDef>: true/false`)_");
        } else {
            // §9.8 inheritance (GH #137): the effective selection includes the
            // base's; mark which entries this file does not declare itself.
            let own = if fm.inherited.is_some() {
                let alias = syscribe_model::variability::feature_id_to_qname(elements);
                Some(syscribe_model::variability::canon_selection(&fm.declared_feature_selections(), &alias))
            } else {
                None
            };
            // ADR-SYS-CFGVAL-002: the features the feature tree implies are part of it, marked.
            let implied = fm.implied_feature_selections();
            let any_inherited = own.as_ref().is_some_and(|o| {
                sel.keys().any(|k| !o.contains_key(k) && !implied.contains_key(k) && !fm.inherited.as_ref().is_some_and(|i| i.derived.contains(k)))
            });
            if any_inherited {
                println!("_Effective selection — entries marked (inherited) come from the derivedFrom base._");
                println!();
            }
            if !implied.is_empty() {
                println!("_Entries marked (implied by …) or (mandatory) are not named: the feature tree selects them._");
                println!();
            }
            // ADR-SYS-CFGVAL-003 decision 7: an own entry that changes an ancestor's value is marked.
            let overridden: std::collections::HashMap<String, String> = match elements.iter().position(|e| std::ptr::eq(e, elem)) {
                Some(idx) if fm.inherited.is_some() => {
                    let ctx = syscribe_model::staging::StageContext::new(elements);
                    ctx.overrides(idx)
                        .into_iter()
                        .filter(|o| !o.param)
                        .map(|o| (o.key, format!(" (overrides {}: {})", syscribe_model::staging::label(&elements[o.from]), o.was.as_bool().unwrap_or_default())))
                        .collect()
                }
                _ => Default::default(),
            };
            if !overridden.is_empty() {
                println!("_Entries marked (overrides …) change the value of the derivedFrom ancestor named, shown after it._");
                println!();
            }
            println!("| Feature | Selected |");
            println!("|---|---|");
            for (feat, on) in &sel {
                let derived = fm.inherited.as_ref().is_some_and(|i| i.derived.contains(feat));
                let mark = match (&own, implied.get(feat)) {
                    _ if derived => " (derived: an abstract feature follows from the concrete ones)".to_string(),
                    _ if overridden.contains_key(feat) => overridden[feat].clone(),
                    (_, Some(Some(child))) => format!(" (implied by {child})"),
                    (_, Some(None)) => " (mandatory)".to_string(),
                    (Some(o), None) if !o.contains_key(feat) => " (inherited)".to_string(),
                    _ => String::new(),
                };
                println!("| {} | {}{} |", feat, on, mark);
            }
        }
    }

    // Binding stage and parameter-value provenance (ADR-SYS-BT-001, REQ-TRS-BT-021/022).
    if fm.element_type.as_ref() == Some(&ElementType::Configuration) {
        if let Some(idx) = elements.iter().position(|e| std::ptr::eq(e, elem)) {
            print_config_provenance(&syscribe_model::provenance::provenance(elements, idx), fm.binding_stage.as_deref());
        }
    }

    // subConfigurations (§14.7, ADR-SYS-HPLE-001) — the other Configuration(s)
    // this one consolidates, local or via a loaded peer repo.
    if let Some(ref subs) = fm.sub_configurations {
        if !subs.is_empty() {
            println!();
            println!("## subConfigurations");
            println!();
            for sc in subs {
                println!("- {}", sc);
            }
        }
    }

    // Features table (inline feature declarations — not Configuration selections)
    if fm.element_type.as_ref() != Some(&ElementType::Configuration) {
    if let Some(ref feats) = fm.features {
        if !feats.is_empty() {
            println!();
            println!("## Features");
            println!();
            // Value and When (GH #601, REQ-TRS-VARVAL-005 #show): every alternative of a gated group with its own
            // value and condition, a bound value with its placeholder.
            println!("| Name | Type | typedBy | Multiplicity | Direction | Value | When |");
            println!("|---|---|---|---|---|---|---|");
            for feat in feats {
                let name = feat.get("name").and_then(|v| v.as_str()).unwrap_or("—");
                let ftype = feat.get("type").and_then(|v| v.as_str()).unwrap_or("—");
                let typed = feat.get("typedBy").or_else(|| feat.get("typed_by"))
                    .map(|v| yaml_strings(v).join(", "))
                    .or_else(|| {
                        // REQ-TRS-FMT-004: a redefining entry with no type has the redefined feature's.
                        feat.as_mapping()
                            .and_then(|m| syscribe_model::redefinition::inherited_type_of_entry(elements, resolver, elem, m))
                            .map(|t| format!("{} (inherited from {})", t.type_ref, t.from))
                    })
                    .or_else(|| {
                        // REQ-TRS-FMT-001: show the type a valued feature takes from its value.
                        feat.as_mapping()
                            .and_then(syscribe_model::feature_keys::inferred_type_of_entry)
                            .map(|t| format!("{t} (inferred)"))
                    })
                    .unwrap_or_default();
                let mult = feat.get("multiplicity").and_then(|v| v.as_str()).unwrap_or("1");
                let dir = feat.get("direction").and_then(|v| v.as_str()).unwrap_or("—");
                let cell = |t: Option<String>| t.map(|t| t.replace('|', "\\|")).unwrap_or_else(|| "—".into());
                let when_text = feat.get("appliesWhen").and_then(|a| syscribe_model::variant_values::condition_text(&[a]));
                let mut value_text = feat.as_mapping().and_then(syscribe_model::variant_values::entry_value_text);
                let mut when_text = when_text;
                if lens.is_none() {
                    // the windows of the parameter a value is bound to and of the gate features (no Configuration)
                    if let (Some(v), Some(raw)) = (value_text.as_mut(), feat.get("value").or_else(|| feat.get("default"))) {
                        v.push_str(&syscribe_model::entry_binding::window_suffix(elements, resolver, raw));
                    }
                    when_text = when_text.map(|w| syscribe_model::entry_binding::annotate_condition(&w, &windows));
                } else if let Some(b) = bindings.iter().find(|b| b.list == "features" && b.path == name && b.when == when_text) {
                    // only what is still open is marked (owner decision 1)
                    if let (Some(v), Some(m)) = (value_text.as_mut(), b.value_mark()) {
                        v.push_str(&format!(" {m}"));
                    }
                    if let (Some(w), Some(m)) = (when_text.as_mut(), b.when_mark()) {
                        w.push_str(&format!(" {m}"));
                    }
                }
                let value = cell(value_text);
                let when = cell(when_text);
                println!("| {} | {} | {} | {} | {} | {} | {} |", name, ftype, typed, mult, dir, value, when);
            }
        }
    }
    }

    // Realisation (GH #616, REQ-TRS-BT-049 #show): the latest stage the element's realisation accepts a decision, and
    // each item it consumes with its window; under `--config`, the items that Configuration leaves late.
    {
        let full = lens.map(|(_, f)| f).unwrap_or(elements);
        let cfg_idx = lens.and_then(|(c, f)| syscribe_model::entry_binding::config_index(f, c));
        if let Some(r) = syscribe_model::realisation::realisation_of(full, &elem.qualified_name, cfg_idx) {
            println!();
            println!("## Realisation");
            println!();
            let how = if r.derived { " (derived: the build stage, `[variability] build_stage`)" } else { "" };
            println!("- realisedAt: {}{how}", r.stage.name());
            if r.consumes.is_empty() {
                println!("- consumes: (nothing with a binding window)");
            } else {
                println!("- consumes:");
                for c in &r.consumes {
                    let window = c.window.map(|w| format!(" [{}]", w.describe())).unwrap_or_default();
                    let mark = match (c.late, &c.decided_at) {
                        (Some(true), Some(at)) => format!(" — late: decided at {at}, after {}", r.stage.name()),
                        (Some(true), None) => format!(" — late: open at {}", r.stage.name()),
                        (Some(false), Some(at)) => format!(" — decided at {at}"),
                        _ => String::new(),
                    };
                    println!("  - {} {}{window} {}{mark}", c.kind.name(), c.item, c.via);
                }
            }
        }
    }

    // Lifecycle of a feature (ADR-SYS-FEATLIFE-001 decision 6): status, replacement, and the
    // Configurations that select it by their status. Only for a feature that is not active.
    {
        let full = lens.map(|(_, f)| f).unwrap_or(elements);
        if let Some(l) = feature_lifecycle_json(full, elem) {
            let list = |v: &serde_json::Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
            println!();
            println!("## Lifecycle");
            println!();
            println!("- status: {}", l["status"].as_str().unwrap_or(""));
            if !list(&l["replacedBy"]).is_empty() {
                println!("- replacedBy: {}", list(&l["replacedBy"]));
                if list(&l["replacement"]) != list(&l["replacedBy"]) && !list(&l["replacement"]).is_empty() {
                    println!("- replacement (end of the chain): {}", list(&l["replacement"]));
                }
            }
            let by = syscribe_model::feature_lifecycle::selected_by(full, &elem.qualified_name);
            if by.is_empty() {
                println!("- selected by: (no Configuration)");
            } else {
                println!("- selected by:");
                for (st, cs) in by {
                    println!("  - {st}: {}", cs.join(", "));
                }
            }
        }
    }

    // Refined by (MagicGrid «refine», REQ-TRS-MG-001) — the use cases that
    // `refines:` this requirement. Keyed by stable id when present, else qname.
    let mg_key = fm.id.as_deref().unwrap_or(elem.qualified_name.as_str());
    if let Some(ucs) = val.refined_by.get(mg_key) {
        if !ucs.is_empty() {
            println!();
            println!("## Refined by");
            println!();
            println!("| Use Case | Type | Status |");
            println!("|---|---|---|");
            let mut sorted = ucs.clone();
            sorted.sort();
            for uc_ref in &sorted {
                if let Some(uc) = resolve(elements, resolver, uc_ref) {
                    let ty = tl(uc.frontmatter.element_type.as_ref());
                    let st = uc.frontmatter.status.as_deref().unwrap_or("—");
                    println!("| {} | {} | {} |", uc_ref, ty, st);
                } else {
                    println!("| {} | (not found) | — |", uc_ref);
                }
            }
        }
    }

    // Refined by — MoPs (MagicGrid mopRefinedBy, REQ-TRS-MG-008) — the
    // Measurements of Performance whose `mg_mop_refines:` names this MoE. Keyed by
    // stable id when present, else qname (matches the validator's index_key).
    let mop_key = fm.id.as_deref().unwrap_or(elem.qualified_name.as_str());
    if let Some(mops) = val.mop_refined_by.get(mop_key) {
        if !mops.is_empty() {
            println!();
            println!("## Refined by (MoP)");
            println!();
            println!("| MoP | Type | Status |");
            println!("|---|---|---|");
            let mut sorted = mops.clone();
            sorted.sort();
            for mop_ref in &sorted {
                if let Some(mop) = resolve(elements, resolver, mop_ref) {
                    let ty = tl(mop.frontmatter.element_type.as_ref());
                    let st = mop.frontmatter.status.as_deref().unwrap_or("—");
                    println!("| {} | {} | {} |", mop_ref, ty, st);
                } else {
                    println!("| {} | (not found) | — |", mop_ref);
                }
            }
        }
    }

    // Actor participation (MagicGrid actorIn, REQ-TRS-MG-002) — surfaced like the
    // requirement reverse indices: the use cases that name this part as an actor.
    // Keyed by stable id when present, else qualified name (matches the validator).
    let actor_key = fm.id.as_deref().unwrap_or(elem.qualified_name.as_str());
    if let Some(ucs) = val.actor_in.get(actor_key) {
        if !ucs.is_empty() {
            println!();
            println!("## Actor in");
            println!();
            println!("| Use Case | Type | Status |");
            println!("|---|---|---|");
            let mut sorted = ucs.clone();
            sorted.sort();
            for uc_ref in &sorted {
                if let Some(uc) = resolve(elements, resolver, uc_ref) {
                    let ty = tl(uc.frontmatter.element_type.as_ref());
                    let st = uc.frontmatter.status.as_deref().unwrap_or("—");
                    println!("| {} | {} | {} |", uc_ref, ty, st);
                } else {
                    println!("| {} | (not found) | — |", uc_ref);
                }
            }
        }
    }

    // Allocated from (REQ-TRS-ALLOC-001) — the derived reverse index: every
    // source element allocated to this target, aggregated over both authoring
    // forms (`allocatedTo`-on-source and the standalone `Allocation` element).
    // Keyed by stable id when present, else qname (matches the validator).
    let alloc_key = fm.id.as_deref().unwrap_or(elem.qualified_name.as_str());
    if let Some(srcs) = val.allocated_from.get(alloc_key) {
        if !srcs.is_empty() {
            println!();
            println!("## Allocated from");
            println!();
            println!("| Source | Type | Status |");
            println!("|---|---|---|");
            let mut sorted = srcs.clone();
            sorted.sort();
            for src_ref in &sorted {
                if let Some(src) = resolve(elements, resolver, src_ref) {
                    let ty = tl(src.frontmatter.element_type.as_ref());
                    let st = src.frontmatter.status.as_deref().unwrap_or("—");
                    println!("| {} | {} | {} |", src_ref, ty, st);
                } else {
                    println!("| {} | (not found) | — |", src_ref);
                }
            }
        }
    }

    // Derived fields (issue #60) — computed by the derive: block.
    if !elem.derived.is_empty() {
        println!();
        println!("## Derived Fields");
        println!();
        println!("| Field | Value |");
        println!("|---|---|");
        let mut keys: Vec<_> = elem.derived.keys().collect();
        keys.sort();
        for key in keys {
            if let Some(val) = elem.derived.get(key) {
                println!("| {} | {} |", key, custom_field_display(val));
            }
        }
    }

    // A declared project element type (ADR-SYS-USERTYPE-001 D6): its declared fields as a labelled
    // table, numbers in the declared unit, defaults marked; undeclared keys stay below.
    let declared = config.user_types.of(fm.element_type.as_ref());
    if let Some(decl) = declared {
        let rows = syscribe_model::user_types::field_rows(elem, decl);
        println!();
        println!("## {} fields", decl.name);
        println!();
        if fm.status.is_none() {
            if let Some(s) = decl.initial_status() {
                println!("status: {s} (default)");
                println!();
            }
        }
        println!("| Field | Value | Type |");
        println!("|---|---|---|");
        for r in &rows {
            println!("| {} | {}{} | {} |", r.name, r.value.replace('|', "\\|"), if r.is_default { " (default)" } else { "" }, r.value_type.replace('|', "\\|"));
        }
    }
    // Custom fields (GH #39) — read-only labelled section; scalars inline, lists
    // comma-joined. Absent → no section. Keys render in sorted order (BTreeMap).
    let undeclared: Vec<(&String, &serde_yaml::Value)> = match declared {
        Some(d) => fm.custom_fields.iter().filter(|(k, _)| d.field_for_key(k).is_none()).collect(),
        None => fm.custom_fields.iter().collect(),
    };
    if !undeclared.is_empty() {
        println!();
        println!("## Custom Fields");
        println!();
        println!("| Field | Value |");
        println!("|---|---|");
        for (key, value) in undeclared {
            println!("| {} | {} |", key, custom_field_display(value));
        }
    }

    // Structural and behavioral content authored in the frontmatter (GH #205): shown so an
    // author can confirm what was parsed.
    {
        let mut sections: Vec<(&str, Vec<String>)> = Vec::new();
        let one = |v: &serde_yaml::Value| -> String {
            serde_yaml::to_string(v).unwrap_or_default().trim().replace('\n', "; ")
        };
        let mut add = |name: &'static str, list: Option<&Vec<serde_yaml::Value>>| {
            if let Some(l) = list.filter(|l| !l.is_empty()) {
                sections.push((name, l.iter().map(&one).collect()));
            }
        };
        add("ends", fm.ends.as_ref());
        add("connections", fm.connections.as_ref());
        add("bindingConnections", fm.binding_connections.as_ref());
        add("flowConnections", fm.flow_connections.as_ref());
        add("successionConnections", fm.succession_connections.as_ref());
        add("parameters", fm.parameters.as_ref());
        add("subActions", fm.sub_actions.as_ref());
        add("controlNodes", fm.control_nodes.as_ref());
        add("performs", fm.performs.as_ref());
        add("timeSlices", fm.time_slices.as_ref());
        add("snapshots", fm.snapshots.as_ref());
        add("imports", fm.imports.as_ref());
        add("aliases", fm.aliases.as_ref());
        add("expose", fm.expose.as_ref());
        if let Some(es) = fm.exhibits_states.as_ref().filter(|e| !e.is_empty()) {
            sections.push(("exhibitsStates", es.clone()));
        }
        if let Some(c) = &fm.conjugates {
            sections.push(("conjugates", vec![c.clone()]));
        }
        if fm.is_conjugated == Some(true) {
            sections.push(("isConjugated", vec!["true".to_string()]));
        }
        for (name, items) in sections {
            println!();
            println!("## {name}");
            println!();
            for i in items {
                println!("- {i}");
            }
        }
    }

    // Amendment history (GH #454): one row per well-formed entry, in authored order.
    {
        let (amendments, _) = syscribe_model::amendments::parse(elem);
        if !amendments.is_empty() {
            println!();
            println!("## Amendments");
            println!();
            println!("| Date | Kind | By | Reason | Ref |");
            println!("|---|---|---|---|---|");
            let cell = |s: &str| s.replace('|', "\\|").replace('\n', " ");
            for a in &amendments {
                println!(
                    "| {} | {} | {} | {} | {} |",
                    a.date,
                    a.kind,
                    cell(&a.by),
                    cell(&a.reason),
                    a.reference.as_deref().map(cell).unwrap_or_default()
                );
            }
        }
    }

    // Link provenance (ADR-SYS-LINKPROV-001): how each recorded link was asserted and whether it was reviewed.
    {
        let actors = syscribe_model::link_provenance::actors(config.model_root.as_deref());
        // An element without a file of its own keeps them on its anchor (GH #575).
        let entries = syscribe_model::link_provenance::entries_for(elements, elem);
        if !entries.is_empty() {
            println!();
            println!("## Link provenance");
            println!();
            println!("| Target | State | Provenance |");
            println!("|---|---|---|");
            for (t, e) in &entries {
                println!("| {t} | {} | {} |", e.state(&actors).name(), crate::linkreview::describe(e));
            }
        }
    }

    // Doc
    // Item anchors `{#slug}` are an authoring aid, not display text (GH #453).
    // Value references `{{Elem.attr}}` render as the value and its unit (GH #452).
    let shown_doc = syscribe_model::value_refs::render(elements, resolver, &syscribe_model::req_items::strip_anchors(&elem.doc));
    let doc = shown_doc.trim();
    if !doc.is_empty() {
        println!();
        println!("## Documentation");
        println!();
        println!("{}", doc);
    }
    // The overlay body of an imported element: its local notes, after the source text (REQ-TRS-OVERLAY-009).
    if let Some(notes) = syscribe_model::overlay::local_notes(elem) {
        let shown = syscribe_model::value_refs::render(elements, resolver, notes);
        println!();
        println!("## Local notes");
        println!();
        println!("{}", shown.trim());
    }
    // §3.10 locale documentation variants (REQ-TRS-PARSE-010): one section per
    // attached locale, in sorted order.
    for (locale, body) in &elem.locale_docs {
        let body = body.trim();
        if body.is_empty() {
            continue;
        }
        println!();
        println!("## Documentation ({})", locale);
        println!();
        println!("{}", body);
    }
    // §3.10 `about:` comments (REQ-TRS-PARSE-011): one section per comment
    // naming this element, in walk order, with its source file.
    for note in &elem.about_notes {
        println!();
        println!("## Note: {}", note.name);
        println!();
        match &note.locale {
            Some(l) => println!("_From `{}` ({})._", note.file, l),
            None => println!("_From `{}`._", note.file),
        }
        let body = note.body.trim();
        if !body.is_empty() {
            println!();
            println!("{}", body);
        }
    }

    // Members (REQ-TRS-PKG-001, GH #120) — generated from the directory tree,
    // never from `_index.md` prose: the element's direct children (the same
    // notion `ls` uses), sorted by qualified name. Always shown for a package
    // (with an explicit empty state); for any other type only when it actually
    // owns children, so non-package `show` output is otherwise unchanged. Not
    // part of the "Related:" footer, so `--no-related` keeps it.
    let members = syscribe_model::members::direct_members(elements, &elem.qualified_name);
    if syscribe_model::members::is_package(elem) || !members.is_empty() {
        println!();
        println!("## Members ({})", members.len());
        println!();
        if members.is_empty() {
            println!("_(no members)_");
        } else {
            println!("| Element | Type | Name | Status |");
            println!("|---|---|---|---|");
            for m in &members {
                println!(
                    "| {} | {} | {} | {} |",
                    syscribe_model::members::member_label(m),
                    tl(m.frontmatter.element_type.as_ref()),
                    m.frontmatter.name.as_deref().unwrap_or("—"),
                    m.frontmatter.status.as_deref().unwrap_or("—"),
                );
            }
        }
    }

    // Related commands footer (issue #117): re-surface the traceability
    // commands that already exist and answer the natural next questions
    // about this same element, right where an agent/human is already
    // looking. Text-mode only (`show` has no `--json` mode to preserve);
    // suppressible with `--no-related` for scripting/piping contexts.
    if show_related {
        let id = cfg_id(elem);
        let related = related_commands(fm.element_type.as_ref());
        if !related.is_empty() {
            println!();
            println!("Related:");
            for (cmd, desc) in related {
                println!("  syscribe {:<14} {:<20} {}", cmd, id, desc);
            }
        }
    }
}

/// Type-appropriate follow-up commands for `show`'s "Related:" footer
/// (issue #117): `trace`/`who-verifies` only make sense for a `Requirement`
/// (they're req-id-shaped queries); `connectivity`/`n2` only for elements
/// that actually sit on the connection/interface graph. `impact` and `refs`
/// are graph-generic and offered for every type.
fn related_commands(elem_type: Option<&ElementType>) -> Vec<(&'static str, &'static str)> {
    match elem_type {
        Some(ElementType::Requirement) => vec![
            ("trace", "full traceability slice"),
            ("who-verifies", "verifying TestCases"),
            ("impact", "downstream/upstream change impact"),
            ("refs", "inbound references"),
        ],
        Some(
            ElementType::PartDef
            | ElementType::Part
            | ElementType::ItemDef
            | ElementType::Item
            | ElementType::PortDef
            | ElementType::Port
            | ElementType::ConnectionDef
            | ElementType::Connection
            | ElementType::InterfaceDef
            | ElementType::Interface
            | ElementType::ActionDef
            | ElementType::Action,
        ) => vec![
            ("impact", "downstream/upstream change impact"),
            ("connectivity", "connection-graph subgraph"),
            ("n2", "N² interface matrix"),
            ("refs", "inbound references"),
        ],
        Some(_) => vec![
            ("impact", "downstream/upstream change impact"),
            ("refs", "inbound references"),
        ],
        None => vec![],
    }
}

// ── cmd: ls ──────────────────────────────────────────────────────────────────

/// `Requirements/System` → `Requirements::System` (GH #231). Only a scope that does not
/// already contain `::` and does contain `/` is rewritten.
fn path_to_qname(s: &str) -> Option<String> {
    (s.contains('/') && !s.contains("::")).then(|| s.trim_matches('/').replace('/', "::"))
}

/// The longest leading part of `qname` that is an existing package/element, for a hint.
fn nearest_scope<'a>(elements: &'a [RawElement], qname: &str) -> Option<&'a str> {
    let mut parts: Vec<&str> = qname.split("::").collect();
    while parts.pop().is_some() && !parts.is_empty() {
        let cand = parts.join("::");
        if let Some(e) = elements.iter().find(|e| e.qualified_name == cand) {
            return Some(e.qualified_name.as_str());
        }
    }
    None
}

pub fn cmd_ls(elements: &[RawElement], parent: &str, wheres: &[CustomWhere]) {
    let converted = path_to_qname(parent);
    let parent = match &converted {
        Some(q) if ns_children(elements, q).len() + usize::from(elements.iter().any(|e| &e.qualified_name == q)) > 0 => q.as_str(),
        _ => parent,
    };
    let mut children = ns_children(elements, parent);
    // `--where` custom-field predicates (GH #39) — ANDed with each other.
    children.retain(|c| wheres.iter().all(|w| where_matches(elements, c, w, false)));
    if children.is_empty() {
        if parent.is_empty() {
            eprintln!("No top-level elements found.");
        } else {
            eprintln!("No children found for: {parent}");
            // Hint only when the scope itself does not exist; an existing, childless or
            // filtered-out scope needs no suggestion.
            let q = path_to_qname(parent).unwrap_or_else(|| parent.to_string());
            if !elements.iter().any(|e| e.qualified_name == q) {
                if q != parent {
                    eprintln!("(scopes use `::`, e.g. `{q}`)");
                }
                if let Some(near) = nearest_scope(elements, &q) {
                    eprintln!("did you mean `{near}`?");
                }
            }
        }
        return;
    }
    let header = if parent.is_empty() { "(root)".to_string() } else { parent.to_string() };
    println!("# {header}");
    println!();
    println!("| Name | Qualified Name | Type |");
    println!("|---|---|---|");
    for child in &children {
        let name = child
            .qualified_name
            .split("::")
            .last()
            .unwrap_or(&child.qualified_name);
        let type_str = tl(child.frontmatter.element_type.as_ref());
        let id_suffix = child
            .frontmatter
            .id
            .as_deref()
            .map(|id| format!(" `{id}`"))
            .unwrap_or_default();
        println!("| {}{} | {} | {} |", name, id_suffix, child.qualified_name, type_str);
    }
    println!();
    println!("{} element(s)", children.len());
}

// ── cmd: tree ────────────────────────────────────────────────────────────────

pub fn cmd_tree(elements: &[RawElement], root: &str) {
    let header = if root.is_empty() { "(root)" } else { root };
    println!("{}", header);
    print_tree_level(elements, root, "", true);
}

fn print_tree_level(elements: &[RawElement], parent: &str, prefix: &str, _is_root: bool) {
    let children = ns_children(elements, parent);
    let n = children.len();
    for (i, child) in children.iter().enumerate() {
        let last = i == n - 1;
        let connector = if last { "└──" } else { "├──" };
        let name = child
            .qualified_name
            .split("::")
            .last()
            .unwrap_or(&child.qualified_name);
        let type_str = tl(child.frontmatter.element_type.as_ref());
        let id_tag = child
            .frontmatter
            .id
            .as_deref()
            .map(|id| format!(" [{id}]"))
            .unwrap_or_default();
        println!("{}{} {} [{}]{}", prefix, connector, name, type_str, id_tag);
        let child_prefix = format!("{}{}   ", prefix, if last { " " } else { "│" });
        print_tree_level(elements, &child.qualified_name, &child_prefix, false);
    }
}

// ── cmd: find ────────────────────────────────────────────────────────────────

pub fn cmd_untyped(elements: &[RawElement]) {
    let mut matches: Vec<&RawElement> = elements
        .iter()
        .filter(|e| e.frontmatter.element_type.is_none())
        .collect();

    if matches.is_empty() {
        println!("All elements have a type.");
        return;
    }

    matches.sort_by_key(|e| e.qualified_name.as_str());

    println!("| Qualified Name | File |");
    println!("|---|---|");
    for e in &matches {
        println!("| {} | {} |", e.qualified_name, e.file_path);
    }
    println!();
    println!("{} untyped element(s)", matches.len());
}

pub fn cmd_types(elements: &[RawElement]) {
    use std::collections::HashMap;
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for e in elements {
        let label = tl(e.frontmatter.element_type.as_ref());
        *counts.entry(label).or_insert(0) += 1;
    }
    let mut rows: Vec<(&str, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    println!("| Type | Count |");
    println!("|---|---|");
    for (label, count) in &rows {
        println!("| {} | {} |", label, count);
    }
}

/// Whether `name` names `qname` (or one of its ancestors): by full reference or last `::` segment.
fn names_stereotype(qname: &str, name: &str) -> bool {
    qname == name || qname.rsplit("::").next() == Some(name)
}

/// Whether `e` applies stereotype `name` — or a specialisation of it (REQ-TRS-META-030) — by full
/// reference or last `::` segment.
fn applies_stereotype(elements: &[RawElement], e: &RawElement, name: &str) -> bool {
    with_resolver(elements, |resolver| {
        syscribe_model::tagged_values::effective_applications(elements, resolver, e)
            .iter()
            .any(|a| a.lineage.iter().any(|q| names_stereotype(q, name)))
    })
}

/// `--metadata` clauses (REQ-TRS-META-021): every clause must hold; a clause is a comma list of
/// alternatives, any of which may hold; a leading `!` on an alternative negates it.
pub(crate) fn metadata_clauses_hold(elements: &[RawElement], e: &RawElement, clauses: &[&str]) -> bool {
    clauses.iter().all(|clause| {
        clause.split(',').map(str::trim).filter(|a| !a.is_empty()).any(|alt| match alt.strip_prefix('!') {
            Some(name) => !applies_stereotype(elements, e, name),
            None => applies_stereotype(elements, e, alt),
        })
    })
}

/// The `--metadata` names that match no `MetadataDef` of the model and are applied by no element
/// (a typo, rather than a stereotype nothing happens to carry).
pub fn unknown_metadata_names(elements: &[RawElement], clauses: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for name in clauses.iter().flat_map(|c| c.split(',')).map(|a| a.trim().trim_start_matches('!')).filter(|a| !a.is_empty()) {
        let is_def = elements.iter().any(|e| {
            e.frontmatter.element_type == Some(ElementType::MetadataDef)
                && (e.qualified_name == name || e.qualified_name.rsplit("::").next() == Some(name))
        });
        if !is_def && !elements.iter().any(|e| applies_stereotype(elements, e, name)) && !out.iter().any(|o| o == name) {
            out.push(name.to_string());
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn cmd_list(
    elements: &[RawElement],
    type_filter: &str,
    scope: &str,
    tags: &[&str],
    feature: Option<&str>,
    metadata: &[&str],
    status: Option<&str>,
    sil: Option<&str>,
    has_wcet: bool,
    open_questions: bool,
    wheres: &[CustomWhere],
    json: bool,
    peers: Option<&syscribe_model::config::ValidateConfig>,
    config: &syscribe_model::config::ValidateConfig,
    priority: &[syscribe_model::priority::Level],
) {
    let claim_ttl = config.claim_ttl();
    // `--feature <F>`: keep only elements whose `appliesWhen:` names F as an
    // operand. The feature must resolve to a known FeatureDef.
    if let Some(feat) = feature {
        let known = elements.iter().any(|e| {
            e.frontmatter.element_type.as_ref()
                == Some(&syscribe_model::element::ElementType::FeatureDef)
                && (e.qualified_name == feat || e.frontmatter.id.as_deref() == Some(feat))
        });
        if !known {
            eprintln!("Error: unknown feature '{}' (no matching FeatureDef)", feat);
            std::process::exit(1);
        }
    }
    // Effective appliesWhen honours transitive package conditioning (REQ-TRS-VAR-006).
    let lpkg = syscribe_model::variability::package_conditions(elements);
    // `appliesWhen:` operands may name the feature by qualified name or by `FEAT-*` id.
    let feature_names: Vec<&str> = feature
        .and_then(|feat| {
            elements.iter().find(|e| {
                e.frontmatter.element_type.as_ref() == Some(&syscribe_model::element::ElementType::FeatureDef)
                    && (e.qualified_name == feat || e.frontmatter.id.as_deref() == Some(feat))
            })
        })
        .map(|f| std::iter::once(f.qualified_name.as_str()).chain(f.frontmatter.id.as_deref()).collect())
        .unwrap_or_default();
    let lalias = syscribe_model::variability::feature_id_to_qname(elements);
    let gates_feature = |e: &RawElement, _feat: &str| -> bool {
        let own = match syscribe_model::variability::effective_expr(e, &lpkg) {
            Some(expr) => expr.operands().iter().any(|o| feature_names.iter().any(|n| n == o)),
            None => false,
        };
        // GH #601 (REQ-TRS-VARVAL-002): an element whose inline entry is gated by the feature (or one beneath it)
        own || feature_names.first().is_some_and(|q| !syscribe_model::variant_values::gated_entries(e, q, &lalias).is_empty())
    };

    let type_filter_lc = type_filter.to_lowercase();
    let mut matches: Vec<&RawElement> = elements
        .iter()
        .filter(|e| type_matches(e.frontmatter.element_type.as_ref(), type_filter))
        .filter(|e| scope.is_empty() || e.qualified_name.starts_with(scope))
        // Multi-tag AND: all specified tags must be present (REQ-TRS-TAG-002).
        .filter(|e| {
            tags.is_empty() || {
                let elem_tags = e.frontmatter.tags.as_deref().unwrap_or(&[]);
                tags.iter().all(|t| elem_tags.iter().any(|x| x == t))
            }
        })
        .filter(|e| feature.is_none_or(|feat| gates_feature(e, feat)))
        // `--metadata <Def>`: keep only elements that apply that stereotype (MetadataDef),
        // matched by full ref or last `::` segment (REQ-TRS-META-001).
        .filter(|e| metadata_clauses_hold(elements, e, metadata))
        // `--status <s>`: keep only elements whose `status:` equals s exactly.
        .filter(|e| status.is_none_or(|s| e.frontmatter.status.as_deref() == Some(s)))
        // `--sil <v>`: one flag covers SIL and ASIL — match when `silLevel`
        // (integer) stringifies to v OR `asilLevel` equals v.
        .filter(|e| {
            sil.is_none_or(|v| {
                e.frontmatter.sil_level.is_some_and(|n| n.to_string() == v)
                    || e.frontmatter.asil_level.as_deref() == Some(v)
            })
        })
        // `--has-wcet`: keep only elements that declare a non-empty `wcet:`.
        .filter(|e| !has_wcet || e.frontmatter.wcet.as_deref().is_some_and(|w| !w.trim().is_empty()))
        // `--open-questions` (GH #436): only PlanningItems with at least one `open` question.
        .filter(|e| !open_questions || syscribe_model::questions::parse(e).0.iter().any(|q| q.status == "open"))
        // `--priority <levels>` (GH #622, REQ-TRS-PLANITEM-014): PlanningItems whose own priority is one of
        // them; an absent priority ranks (and matches) as medium.
        .filter(|e| {
            priority.is_empty()
                || (e.frontmatter.element_type == Some(syscribe_model::element::ElementType::PlanningItem)
                    && priority.contains(&syscribe_model::priority::own_rank(e)))
        })
        // `--where custom.<key>…` (GH #39): custom-field predicates, ANDed.
        .filter(|e| wheres.iter().all(|w| where_matches(elements, e, w, false)))
        .collect();

    matches.sort_by_key(|e| e.qualified_name.as_str());

    // `--repos` (ADR-SYS-REPO-001 §6, REQ-TRS-REPO-004): peer elements of the type,
    // shown under their display name and tagged with their repo. Filters that need
    // the local model (`--feature`, `--metadata`, `--where`, `--open-questions`)
    // keep peer elements out; the others apply as they do locally.
    let mut peer_rows: Vec<(&RawElement, String, &str)> = Vec::new();
    if let Some(vcfg) = peers {
        let local_only = feature.is_some() || !metadata.is_empty() || !wheres.is_empty() || open_questions || !priority.is_empty();
        for repo in vcfg.repos.iter().filter(|_| !local_only) {
            for e in &repo.model.elements {
                if !type_matches(e.frontmatter.element_type.as_ref(), type_filter) {
                    continue;
                }
                let shown = vcfg.peer_display_name(&syscribe_model::config::PeerElement { repo, elem: e });
                let keep = (scope.is_empty() || shown.starts_with(scope))
                    && (tags.is_empty() || {
                        let elem_tags = e.frontmatter.tags.as_deref().unwrap_or(&[]);
                        tags.iter().all(|t| elem_tags.iter().any(|x| x == t))
                    })
                    && status.is_none_or(|s| e.frontmatter.status.as_deref() == Some(s))
                    && sil.is_none_or(|v| {
                        e.frontmatter.sil_level.is_some_and(|n| n.to_string() == v) || e.frontmatter.asil_level.as_deref() == Some(v)
                    })
                    && (!has_wcet || e.frontmatter.wcet.as_deref().is_some_and(|w| !w.trim().is_empty()));
                if keep {
                    peer_rows.push((e, shown, repo.alias.as_str()));
                }
            }
        }
        peer_rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(b.2)));
    }

    let is_testcase = type_filter_lc == "testcase";
    let is_aou = type_filter_lc == "assumptionofuse";
    let is_planning_item = type_filter_lc == "planningitem";

    // `--json`: emit a JSON array of the (filtered) elements. TestCase gets
    // extra fields a CI runner needs (REQ-TRS-OUT-014); other types get the
    // generic set.
    if json {
        let list_resolver = Resolver::new(elements);
        let priorities = if is_planning_item { syscribe_model::priority::compute_with(elements, &list_resolver) } else { Default::default() };
        let items: Vec<_> = matches
            .iter()
            .map(|e| {
                let mut obj = serde_json::json!({
                    "qualifiedName": e.qualified_name,
                    "type": tl(e.frontmatter.element_type.as_ref()),
                    "name": e.frontmatter.name,
                    "id": e.frontmatter.id,
                    "status": e.frontmatter.status,
                    "silLevel": e.frontmatter.sil_level,
                    "asilLevel": e.frontmatter.asil_level,
                    "wcet": e.frontmatter.wcet,
                });
                // Stereotype applications as `{def, values, defaulted}`, defaults filled in
                // (REQ-TRS-META-012); the key is absent when the element applies none.
                if let Some(apps) = syscribe_model::tagged_values::applications_json(elements, &list_resolver, e) {
                    obj.as_object_mut().unwrap().insert("metadata".into(), apps);
                }
                if is_testcase {
                    let verifies: Vec<&str> = e.frontmatter.verifies
                        .as_deref().unwrap_or(&[])
                        .iter().map(|v| v.as_str()).collect();
                    let tags_list: Vec<&str> = e.frontmatter.tags
                        .as_deref().unwrap_or(&[])
                        .iter().map(|s| s.as_str()).collect();
                    let tf = e.frontmatter.test_functions
                        .as_deref().unwrap_or(&[]).to_vec();
                    obj.as_object_mut().unwrap().extend([
                        ("testLevel".into(), serde_json::json!(e.frontmatter.test_level)),
                        ("verifies".into(), serde_json::json!(verifies)),
                        ("tags".into(), serde_json::json!(tags_list)),
                        ("sourceFile".into(), serde_json::json!(e.frontmatter.source_file)),
                        ("testFunctions".into(), serde_json::json!(tf)),
                    ]);
                } else if is_aou {
                    let applies_to: Vec<&str> = e.frontmatter.applies_to
                        .as_deref().unwrap_or(&[])
                        .iter().map(|s| s.as_str()).collect();
                    let body = if e.doc.trim().is_empty() {
                        serde_json::Value::Null
                    } else {
                        serde_json::json!(e.doc.trim())
                    };
                    obj.as_object_mut().unwrap().extend([
                        ("appliesTo".into(), serde_json::json!(applies_to)),
                        ("body".into(), body),
                    ]);
                } else if is_planning_item {
                    // `claimedBy`/`claimedAt` (issue #115): so an orchestrating process
                    // can answer "is anyone already on this?" from `list PlanningItem
                    // --status in_progress --json` without re-parsing every file.
                    obj.as_object_mut().unwrap().extend([
                        ("claimedBy".into(), serde_json::json!(e.frontmatter.claimed_by)),
                        ("claimedAt".into(), serde_json::json!(e.frontmatter.claimed_at)),
                        // GH #485: a claim older than `[agents] claim_ttl` no longer holds the item.
                        (
                            "claimExpired".into(),
                            serde_json::json!(syscribe_model::claim_lease::claim(e, claim_ttl, syscribe_model::claim_lease::now()).is_some_and(|c| c.is_expired())),
                        ),
                        (
                            "openQuestions".into(),
                            serde_json::json!(syscribe_model::questions::parse(e).0.iter().filter(|q| q.status == "open").count()),
                        ),
                    ]);
                    // GH #624 (REQ-TRS-PLANITEM-019 #list): `{total, met, waived}` for an item that declares criteria.
                    let acc = syscribe_model::acceptance::evaluate_with_config(e, elements, &list_resolver, config);
                    if !acc.is_empty() {
                        obj.as_object_mut().unwrap().insert("acceptance".into(), syscribe_model::acceptance::counts(&acc));
                    }
                    // GH #622: own and effective priority, and what raised it.
                    obj.as_object_mut().unwrap().extend(priorities.of(e).json_fields().map(|(k, v)| (k.to_string(), v)));
                }
                obj
            })
            .collect();
        let mut items = items;
        for (e, shown, alias) in &peer_rows {
            items.push(serde_json::json!({
                "qualifiedName": shown,
                "type": tl(e.frontmatter.element_type.as_ref()),
                "name": e.frontmatter.name,
                "id": e.frontmatter.id,
                "status": e.frontmatter.status,
                "silLevel": e.frontmatter.sil_level,
                "asilLevel": e.frontmatter.asil_level,
                "wcet": e.frontmatter.wcet,
                "repo": alias,
                "peerQualifiedName": e.qualified_name,
                "file": e.file_path,
            }));
        }
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
        return;
    }

    if matches.is_empty() && peer_rows.is_empty() {
        let scope_note = if scope.is_empty() { String::new() } else { format!(" in `{scope}`") };
        println!("No `{type_filter}` elements found{scope_note}.");
        return;
    }

    let scope_note = if scope.is_empty() { String::new() } else { format!(" in `{scope}`") };
    println!("# {} elements{} ({})", type_filter, scope_note, matches.len() + peer_rows.len());
    println!();

    if is_testcase {
        // TestCase-specific table: columns useful for test-execution planning
        // (REQ-TRS-OUT-014).
        println!("| ID | Name | Level | Status | Verifies | Tags |");
        println!("|---|---|---|---|---|---|");
        for e in &matches {
            let id = e.frontmatter.id.as_deref().unwrap_or("—");
            let name = e.frontmatter.name.as_deref().unwrap_or("—");
            let level = e.frontmatter.test_level.as_deref().unwrap_or("—");
            let status = e.frontmatter.status.as_deref().unwrap_or("—");
            let verifies = {
                let vs: Vec<&str> = e.frontmatter.verifies
                    .as_deref().unwrap_or(&[])
                    .iter().map(|v| v.as_str()).collect();
                if vs.is_empty() { "—".to_string() } else { vs.join(", ") }
            };
            let tags_col = {
                let ts: Vec<&str> = e.frontmatter.tags
                    .as_deref().unwrap_or(&[])
                    .iter().map(|s| s.as_str()).collect();
                if ts.is_empty() { "—".to_string() } else { ts.join(", ") }
            };
            println!("| {} | {} | {} | {} | {} | {} |",
                id, name, level, status, verifies, tags_col);
        }
        for (e, shown, alias) in &peer_rows {
            let fm = &e.frontmatter;
            println!(
                "| {} [repo {}] | {} | {} | {} | {} | {} |",
                fm.id.as_deref().unwrap_or(shown),
                alias,
                fm.name.as_deref().unwrap_or("—"),
                fm.test_level.as_deref().unwrap_or("—"),
                fm.status.as_deref().unwrap_or("—"),
                fm.verifies.as_deref().filter(|v| !v.is_empty()).map(|v| v.join(", ")).unwrap_or_else(|| "—".into()),
                fm.tags.as_deref().filter(|v| !v.is_empty()).map(|v| v.join(", ")).unwrap_or_else(|| "—".into()),
            );
        }
    } else if is_aou {
        // AssumptionOfUse SRAC-oriented table (REQ-TRS-OUT-015).
        println!("| ID | Name | Applies To | Status |");
        println!("|---|---|---|---|");
        for e in &matches {
            let id = e.frontmatter.id.as_deref().unwrap_or("—");
            let name = e.frontmatter.name.as_deref().unwrap_or("—");
            let status = e.frontmatter.status.as_deref().unwrap_or("—");
            let applies = {
                let ts: Vec<&str> = e.frontmatter.applies_to
                    .as_deref().unwrap_or(&[])
                    .iter().map(|s| s.as_str()).collect();
                if ts.is_empty() { "—".to_string() } else { ts.join(", ") }
            };
            println!("| {} | {} | {} | {} |", id, name, applies, status);
        }
        for (e, shown, alias) in &peer_rows {
            let fm = &e.frontmatter;
            println!(
                "| {} [repo {}] | {} | {} | {} |",
                fm.id.as_deref().unwrap_or(shown),
                alias,
                fm.name.as_deref().unwrap_or("—"),
                fm.applies_to.as_deref().filter(|v| !v.is_empty()).map(|v| v.join(", ")).unwrap_or_else(|| "—".into()),
                fm.status.as_deref().unwrap_or("—"),
            );
        }
    } else {
        println!("| Qualified Name | Name / ID | Supertype / TypedBy | File |");
        println!("|---|---|---|---|");
        for e in &matches {
            let label = e.frontmatter.name
                .as_deref()
                .or(e.frontmatter.id.as_deref())
                .unwrap_or("—");
            let classifier = yaml_first_string(e.frontmatter.supertype.as_ref())
                .or_else(|| yaml_first_string(e.frontmatter.typed_by.as_ref()))
                .unwrap_or("—");
            println!("| {} | {} | {} | {} |", e.qualified_name, label, classifier, e.file_path);
        }
        for (e, shown, alias) in &peer_rows {
            let label = e.frontmatter.name.as_deref().or(e.frontmatter.id.as_deref()).unwrap_or("—");
            let classifier = yaml_first_string(e.frontmatter.supertype.as_ref())
                .or_else(|| yaml_first_string(e.frontmatter.typed_by.as_ref()))
                .unwrap_or("—");
            println!("| {} [repo {}] | {} | {} | {} |", shown, alias, label, classifier, e.file_path);
        }
    }
    println!();
}

pub fn cmd_find(elements: &[RawElement], vcfg: &syscribe_model::config::ValidateConfig, pattern: &str, wheres: &[CustomWhere]) {
    // (score, element, shown name, repo) — `repo` is set for a peer element
    // (ADR-SYS-REPO-001 §6), shown under its display name and tagged.
    let mut scored: Vec<(u32, &RawElement, String, Option<&str>)> = elements
        .iter()
        .map(|e| (fuzzy_score(e, pattern), e))
        .filter(|(s, _)| *s > 0)
        // `--where` custom-field predicates (GH #39) — ANDed with the fuzzy match.
        .filter(|(_, e)| wheres.iter().all(|w| where_matches(elements, e, w, false)))
        .map(|(s, e)| (s, e, e.qualified_name.clone(), None))
        .collect();
    for repo in &vcfg.repos {
        let peer = &repo.model.elements;
        for e in peer {
            let s = fuzzy_score(e, pattern);
            if s == 0 || !wheres.iter().all(|w| where_matches(peer, e, w, false)) {
                continue;
            }
            let pe = syscribe_model::config::PeerElement { repo, elem: e };
            scored.push((s, e, vcfg.peer_display_name(&pe), Some(repo.alias.as_str())));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
    scored.truncate(25);

    if scored.is_empty() {
        println!("No matches for `{pattern}`.");
        return;
    }

    println!("# Search: `{}`", pattern);
    println!();
    println!("| Score | Qualified Name | Type | Excerpt |");
    println!("|---|---|---|---|");
    for (score, elem, shown, repo) in &scored {
        let type_str = tl(elem.frontmatter.element_type.as_ref());
        let shown = match repo {
            Some(alias) => format!("{shown} [repo {alias}]"),
            None => shown.clone(),
        };
        // Prefer name or id as excerpt, fall back to doc
        let excerpt = elem
            .frontmatter
            .name
            .as_deref()
            .map(|t| t.to_string())
            .or_else(|| {
                elem.frontmatter
                    .id
                    .as_deref()
                    .map(|id| id.to_string())
            })
            .unwrap_or_else(|| doc_excerpt(&elem.doc, 80));
        println!("| {} | {} | {} | {} |", score, shown, type_str, excerpt);
    }
    println!();
    println!("{} match(es)", scored.len());
}

/// Look up elements by an exact external reference (`extRef`). Prints every
/// element whose `extRef` contains `reference` exactly. Returns `true` when at
/// least one element matched (so the caller can exit non-zero on a miss).
pub fn cmd_extref(elements: &[RawElement], reference: &str, json: bool) -> bool {
    let matches: Vec<&RawElement> = elements
        .iter()
        .filter(|e| {
            e.frontmatter
                .ext_ref
                .as_ref()
                .is_some_and(|refs| refs.iter().any(|r| r == reference))
        })
        .collect();

    if json {
        let items: Vec<_> = matches
            .iter()
            .map(|e| {
                serde_json::json!({
                    "qualifiedName": e.qualified_name,
                    "type": tl(e.frontmatter.element_type.as_ref()),
                    "id": e.frontmatter.id,
                    "extRef": e.frontmatter.ext_ref,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
        return !matches.is_empty();
    }

    if matches.is_empty() {
        println!("No element declares extRef `{reference}`.");
        return false;
    }

    println!("# extRef: `{}`", reference);
    println!();
    println!("| Qualified Name | Type | id |");
    println!("|---|---|---|");
    for e in &matches {
        println!(
            "| {} | {} | {} |",
            e.qualified_name,
            tl(e.frontmatter.element_type.as_ref()),
            e.frontmatter.id.as_deref().unwrap_or("")
        );
    }
    println!();
    println!("{} match(es)", matches.len());
    true
}

// ── cmd: trace ───────────────────────────────────────────────────────────────

pub fn cmd_trace(
    elements: &[RawElement],
    resolver: &Resolver,
    val: &ValidationResult,
    key: &str,
    results: Option<&ResultsData>,
    linked_only: bool,
    model_root: Option<&std::path::Path>,
) {
    // Executed-evidence annotations apply only when a results sidecar is loaded
    // and the caller did not force the linked-only view (issue #21).
    let evidence = if linked_only { None } else { results };
    let Some(elem) = resolve(elements, resolver, key) else {
        eprintln!("Element not found: {key}");
        std::process::exit(1);
    };
    let fm = &elem.frontmatter;

    let id = fm.id.as_deref().unwrap_or(&elem.qualified_name);
    let title = fm.name.as_deref().unwrap_or("(no name)");
    let status = fm.status.as_deref().unwrap_or("—");
    let req_domain = fm.req_domain.as_deref().unwrap_or("—");
    let sil = fm.sil_level.map(|v| v.to_string()).unwrap_or("—".into());
    let asil = fm.asil_level.as_deref().unwrap_or("—");
    let is_parent = val.derived_children.contains_key(id);

    println!("# Trace: {}", id);
    println!();
    println!("**Title:** {}  ", title);
    println!("**Type:** {} ({})  ", tl(fm.element_type.as_ref()), if is_parent { "parent" } else { "leaf" });
    println!("**Status:** {} · domain: {} · SIL: {} · ASIL: {}", status, req_domain, sil, asil);
    println!();

    // REQ-TRS-LINKTYPE-006 — the base-link sections below read the reporting
    // view: a `coverage = true` user-defined link extending derivedFrom/satisfies
    // counts as that base link, labelled `(via <type>)`. Same element order as
    // `elements`, so `resolver` stays valid; borrowed (no change) when unused.
    let cov = syscribe_model::link_types::coverage_view(elements, &syscribe_model::link_types::active());
    let cov_fm = resolver
        .by_qname
        .get(&elem.qualified_name)
        .and_then(|&i| cov.get(i))
        .map(|e| &e.frontmatter)
        .unwrap_or(fm);

    // ── Parameter consumers (consumedBy, REQ-TRS-BT-027) ───────────────────
    // A FeatureDef's parameters can name the elements or source files that read them.
    if fm.element_type.as_ref() == Some(&ElementType::FeatureDef) {
        let mut rows: Vec<(String, String)> = Vec::new();
        for p in fm.parameters.iter().flatten() {
            let serde_yaml::Value::Mapping(m) = p else { continue };
            let get = |k: &str| m.get(serde_yaml::Value::String(k.to_string()));
            let Some(name) = get("name").and_then(|v| v.as_str()) else { continue };
            let by: Vec<String> = match get("consumedBy") {
                Some(serde_yaml::Value::String(x)) => vec![x.clone()],
                Some(serde_yaml::Value::Sequence(items)) => items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect(),
                _ => continue,
            };
            rows.push((name.to_string(), by.join(", ")));
        }
        if !rows.is_empty() {
            println!("## Parameter consumers (`consumedBy`)");
            println!();
            println!("| Parameter | Read by |");
            println!("|---|---|");
            for (n, by) in &rows {
                println!("| {} | {} |", n, by);
            }
            println!();
        }
    }

    // ── Parents (derivedFrom) ─────────────────────────────────────────────
    let parents = cov_fm.derived_from.as_deref().unwrap_or(&[]);
    if !parents.is_empty() {
        println!("## Parents (`derivedFrom`)");
        println!();
        println!("| ID | Title | Status |");
        println!("|---|---|---|");
        for parent_ref in parents {
            if let Some(p) = resolve(elements, resolver, parent_ref) {
                let p_id = p.frontmatter.id.as_deref().unwrap_or(&p.qualified_name);
                let p_title = p.frontmatter.name.as_deref().unwrap_or("—");
                let p_status = p.frontmatter.status.as_deref().unwrap_or("—");
                let via = via_suffix(elements, resolver, elem, syscribe_model::link_types::BaseLink::DerivedFrom, p);
                println!("| {}{} | {} | {} |", p_id, via, p_title, p_status);
            } else {
                println!("| {} | (not found) | — |", parent_ref);
            }
        }
        println!();
    }

    // ── Breakdown ADR ─────────────────────────────────────────────────────
    if let Some(ref adr_ref) = fm.breakdown_adr {
        println!("## Breakdown ADR");
        println!();
        if let Some(adr) = resolve(elements, resolver, adr_ref) {
            let adr_id = adr.frontmatter.id.as_deref().unwrap_or(&adr.qualified_name);
            let adr_title = adr.frontmatter.name.as_deref().unwrap_or("—");
            let adr_status = adr.frontmatter.status.as_deref().unwrap_or("—");
            println!("- **{}** — {} (`{}`)", adr_id, adr_title, adr_status);
        } else {
            println!("- {} (not found)", adr_ref);
        }
        println!();
    }

    // ── Safety Goal (derivedFromSafetyGoal) ──────────────────────────────
    if let Some(ref sg_ref) = fm.derived_from_safety_goal {
        println!("## Safety Goal (`derivedFromSafetyGoal`)");
        println!();
        if let Some(sg) = resolve(elements, resolver, sg_ref) {
            let sg_id = sg.frontmatter.id.as_deref().unwrap_or(&sg.qualified_name);
            let sg_title = sg.frontmatter.name.as_deref().unwrap_or("—");
            // GH #648: a goal with no integrity level prints no empty field.
            let sgf = &sg.frontmatter;
            let level = sgf
                .pl_level
                .as_deref()
                .filter(|p| !p.is_empty())
                .map(|p| format!("PL{p}"))
                .or_else(|| sgf.asil_level.clone().filter(|a| !a.is_empty()))
                .or_else(|| sgf.sil_level.map(|n| format!("SIL {n}")));
            match level {
                Some(level) => println!("- **{}** — {} (`{}`)", sg_id, sg_title, level),
                None => println!("- **{}** — {}", sg_id, sg_title),
            }
        } else {
            println!("- {} (not found)", sg_ref);
        }
        println!();
    }

    // ── Security Goal (derivedFromCybersecurityGoal) ──────────────────────
    if let Some(ref csg_refs) = fm.derived_from_cybersecurity_goal {
        println!("## Security Goal (`derivedFromCybersecurityGoal`)");
        println!();
        for csg_ref in csg_refs {
            if let Some(csg) = resolve(elements, resolver, csg_ref) {
                let csg_id = csg.frontmatter.id.as_deref().unwrap_or(&csg.qualified_name);
                let csg_title = csg.frontmatter.name.as_deref().unwrap_or("—");
                let cal = csg.frontmatter.cal_level.as_deref().unwrap_or("—");
                let prop = csg.frontmatter.security_property.as_ref().map(|p| p.join(", ")).unwrap_or_else(|| "—".to_string());
                println!("- **{}** — {} (`{}` · {})", csg_id, csg_title, cal, prop);
            } else {
                println!("- {} (not found)", csg_ref);
            }
        }
        println!();
    }

    // ── Derived children ─────────────────────────────────────────────────
    if let Some(children) = val.derived_children.get(id) {
        println!("## Derived children");
        println!();
        println!("| ID | Title | Status | Domain |");
        println!("|---|---|---|---|");
        let mut sorted_children = children.clone();
        sorted_children.sort();
        for cid in &sorted_children {
            if let Some(c) = resolve(elements, resolver, cid) {
                let c_title = c.frontmatter.name.as_deref().unwrap_or("—");
                let c_status = c.frontmatter.status.as_deref().unwrap_or("—");
                let c_domain = c.frontmatter.req_domain.as_deref().unwrap_or("—");
                let via = via_suffix(elements, resolver, c, syscribe_model::link_types::BaseLink::DerivedFrom, elem);
                println!("| {}{} | {} | {} | {} |", cid, via, c_title, c_status, c_domain);
            } else {
                println!("| {} | (not found) | — | — |", cid);
            }
        }
        println!();
    }

    // ── Satisfied by ──────────────────────────────────────────────────────
    // Authored entries match by the requirement's id (as before); an entry a
    // `coverage = true` extending link contributed matches by resolution, since
    // such a link may name its target by id or qname.
    let satisfying: Vec<&RawElement> = cov
        .iter()
        .filter(|e| {
            let authored_len = elements
                .get(resolver.by_qname.get(&e.qualified_name).copied().unwrap_or(usize::MAX))
                .and_then(|a| a.frontmatter.satisfies.as_ref())
                .map_or(0, |v| v.len());
            e.frontmatter
                .satisfies
                .as_ref()
                .map(|s| {
                    s.iter().enumerate().any(|(i, r)| {
                        r == id
                            || (i >= authored_len
                                && resolver.resolve_ref(elements, r).is_some_and(|t| t.qualified_name == elem.qualified_name))
                    })
                })
                .unwrap_or(false)
        })
        .collect();
    if satisfying.is_empty() {
        println!("## Satisfied by");
        println!();
        println!("_(none)_");
        println!();
    } else {
        println!("## Satisfied by");
        println!();
        println!("| Qualified Name | Type | Domain |");
        println!("|---|---|---|");
        for e in &satisfying {
            let type_str = tl(e.frontmatter.element_type.as_ref());
            let dom = e.frontmatter.domain.as_deref().unwrap_or("—");
            let via = resolver
                .get(elements, &e.qualified_name)
                .map(|src| via_suffix(elements, resolver, src, syscribe_model::link_types::BaseLink::Satisfies, elem))
                .unwrap_or_default();
            println!("| {}{} | {} | {} |", e.qualified_name, via, type_str, dom);
        }
        println!();
        // GH #330: the executable parts that are a behavioural model of a satisfier.
        let modelled = syscribe_model::models::modelled_by(elements, resolver);
        let rows: Vec<(String, String)> = satisfying
            .iter()
            .flat_map(|e| modelled.get(&e.qualified_name).into_iter().flatten().map(move |m| (e.qualified_name.clone(), m.clone())))
            .collect();
        if !rows.is_empty() {
            println!("## Behavioural models of the satisfiers");
            println!();
            println!("| Satisfier | Modelled by |");
            println!("|---|---|");
            for (s, m) in &rows {
                println!("| {s} | {m} |");
            }
            println!();
        }
    }

    // ── Budget checks (REQ-TRS-BUD-007) ───────────────────────────────────
    if let Some(rb) = crate::budgetcmd::requirement_budget(elements, resolver, model_root, elem) {
        println!("## Budget checks (`budgetChecks`)");
        println!();
        if !rb.checks.is_empty() {
            println!("| Element | Resource | Utilisation | Limit | Result |");
            println!("|---|---|---|---|---|");
            for c in &rb.checks {
                println!("| {} | {} | {:.1}% | {:.1}% ({}) | {} |", c.element, c.resource, c.utilisation * 100.0, c.limit * 100.0, c.limit_source(), c.outcome.label());
            }
            println!();
        }
        println!("{}", rb.verdict_text());
        println!();
    }

    // ── Verified by ──────────────────────────────────────────────────────
    let verifiers = val.verified_by.get(id).cloned().unwrap_or_default();
    if verifiers.is_empty() {
        println!("## Verified by");
        println!();
        println!("_(none)_");
        println!();
    } else {
        println!("## Verified by");
        println!();
        println!("| TC ID | Name | Level | Gherkin Scenarios |");
        println!("|---|---|---|---|");
        let mut sorted_v = verifiers.clone();
        sorted_v.sort();
        for tc_id in &sorted_v {
            if let Some(tc) = resolve(elements, resolver, tc_id) {
                let name = tc
                    .frontmatter
                    .name
                    .as_deref()
                    .unwrap_or_else(|| tc.qualified_name.split("::").last().unwrap_or("—"));
                let level = tc.frontmatter.test_level.as_deref().unwrap_or("—");
                let scenarios = gherkin_count(&tc.doc);
                // Annotate the displayed id with the ingested verdict, when results
                // are present and not linked-only (issue #21).
                let annotated = match evidence {
                    Some(res) => {
                        let word = match tc_verdict(tc, evidence) {
                            TcVerdict::Pass => "pass",
                            TcVerdict::Fail => "fail",
                            TcVerdict::Waived => "waived",
                            TcVerdict::Unknown => "unknown",
                        };
                        // A verdict that rests on another Configuration's evidence is never shown as a direct one
                        // (ADR-SYS-EVXFER-001 rule 8): `TC-X [pass, transferred from CONF-A]`.
                        let mut inner = match res.transfers.get(&syscribe_model::result_join::canonical(tc)) {
                            Some(n) => format!("{word}, {}", n.suffix()),
                            None => word.to_string(),
                        };
                        // A global pass withheld from this Configuration says why (ADR-SYS-EVXFER-002 rule 6).
                        if let Some(w) = res.withheld.get(&syscribe_model::result_join::canonical(tc)) {
                            inner.push_str(&format!("; {}", w.suffix()));
                        }
                        let label = format!("{tc_id} [{inner}]");
                        // A result older than a change to the test or to what it verifies says so (REQ-TRS-RESJOIN-001).
                        let canonical = syscribe_model::result_join::canonical(tc);
                        let label = if syscribe_model::result_join::stale_reasons(tc, res.records_for(&canonical), elements, resolver).is_empty() {
                            label
                        } else {
                            format!("{label} [stale]")
                        };
                        // The environments the test is not passing on, so one rig's failure is not read as another's.
                        let mut bad: Vec<&str> = res
                            .records_for(&canonical)
                            .filter(|r| r.verdict != syscribe_model::results::Verdict::Pass)
                            .filter_map(|r| r.provenance.as_ref()?.environment.as_deref())
                            .collect();
                        bad.sort();
                        bad.dedup();
                        if bad.is_empty() { label } else { format!("{label} @ {}", bad.join(", ")) }
                    }
                    None => tc_id.to_string(),
                };
                let via = via_suffix(elements, resolver, tc, syscribe_model::link_types::BaseLink::Verifies, elem);
                println!("| {}{} | {} | {} | {} |", annotated, via, name, level, scenarios);
            } else {
                println!("| {} | (not found) | — | — |", tc_id);
            }
        }
        println!();
        // Required coverage declared by the plans that include a verifier (ADR-SYS-COVERAGE-001): the worst
        // standing over those plans, with the cells that have no pass.
        if evidence.is_some() {
            let ids: Vec<String> = sorted_v.iter().filter_map(|t| resolve(elements, resolver, t)).map(syscribe_model::result_join::canonical).collect();
            if let Some((worst, rows)) = crate::testplan::requirement_plan_standing(elements, resolver, evidence, &ids) {
                println!("Required coverage: **{worst}** (worst over {} plan{})", rows.len(), if rows.len() == 1 { "" } else { "s" });
                println!();
                for r in rows.iter().filter(|r| r.verdict != "pass") {
                    const SHOWN: usize = 5;
                    let list = r.gaps.iter().take(SHOWN).map(|g| g.describe()).collect::<Vec<_>>().join("; ");
                    let more = if r.gaps.len() > SHOWN { format!("; and {} more", r.gaps.len() - SHOWN) } else { String::new() };
                    println!("- {} {}: {list}{more}", r.plan, r.verdict);
                }
                if rows.iter().any(|r| r.verdict != "pass") {
                    println!();
                }
            }
        }
        // Why a verifier failed: the retained JUnit message and time (GH #258).
        let mut failing: Vec<String> = Vec::new();
        for tc_id in &sorted_v {
            if let Some(tc) = resolve(elements, resolver, tc_id) {
                for n in syscribe_model::results::failure_notes(tc, evidence) {
                    let msg = n.message.as_deref().map(|m| format!(" — {}", syscribe_model::results::one_line(m))).unwrap_or_default();
                    let time = n.time.map(|t| format!(" ({t}s)")).unwrap_or_default();
                    failing.push(format!("- {tc_id}: {}{msg}{time}", n.function));
                }
            }
        }
        if !failing.is_empty() {
            println!("### Failing tests");
            println!();
            for l in failing {
                println!("{l}");
            }
            println!();
        }
    }

    // ── Refined by (MagicGrid «refine», REQ-TRS-MG-001) ───────────────────
    let refiners = val.refined_by.get(id).cloned().unwrap_or_default();
    if refiners.is_empty() {
        println!("## Refined by");
        println!();
        println!("_(none)_");
        println!();
    } else {
        println!("## Refined by");
        println!();
        println!("| Use Case | Type | Status |");
        println!("|---|---|---|");
        let mut sorted_r = refiners.clone();
        sorted_r.sort();
        for uc_ref in &sorted_r {
            if let Some(uc) = resolve(elements, resolver, uc_ref) {
                let ty = tl(uc.frontmatter.element_type.as_ref());
                let st = uc.frontmatter.status.as_deref().unwrap_or("—");
                println!("| {} | {} | {} |", uc_ref, ty, st);
            } else {
                println!("| {} | (not found) | — |", uc_ref);
            }
        }
        println!();
    }

    // ── Custom links (REQ-TRS-LINKTYPE-009) ───────────────────────────────
    // User-defined `links:` leaving this element (under the type name) and
    // entering it (under the type's inverse, or `<type> (inbound)`). Omitted
    // entirely when there are none, so models without link types are unchanged.
    let mut custom_rows: Vec<(String, String, String, String)> = Vec::new(); // (dir, link, other, status)
    let label_of = |e: &RawElement| e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
    for (key, tgt) in custom_outbound_refs(elem) {
        let (other, st) = match resolver.resolve_ref(elements, &tgt) {
            Some(t) => (label_of(t), t.frontmatter.status.clone().unwrap_or_else(|| "—".into())),
            None => (tgt.clone(), "(not found)".into()),
        };
        custom_rows.push(("out".into(), key, other, st));
    }
    for other in elements {
        if std::ptr::eq(other, elem) { continue; }
        for (key, tgt) in custom_outbound_refs(other) {
            if resolver.resolve_ref(elements, &tgt).is_some_and(|t| std::ptr::eq(t, elem)) {
                let st = other.frontmatter.status.clone().unwrap_or_else(|| "—".into());
                custom_rows.push(("in".into(), custom_inbound_label(&key), label_of(other), st));
            }
        }
    }
    if !custom_rows.is_empty() {
        custom_rows.sort();
        custom_rows.dedup();
        println!("## Custom links");
        println!();
        println!("| Direction | Link | Element | Status |");
        println!("|---|---|---|---|");
        for (dir, link, other, st) in &custom_rows {
            println!("| {} | {} | {} | {} |", dir, link, other, st);
        }
        println!();
    }
}

// ── cmd: links ───────────────────────────────────────────────────────────────

pub fn cmd_links(elements: &[RawElement], resolver: &Resolver, vcfg: &syscribe_model::config::ValidateConfig, key: &str) {
    let Some(elem) = resolve(elements, resolver, key) else {
        eprintln!("Element not found: {key}");
        std::process::exit(1);
    };

    println!("# Links: {}", elem.qualified_name);
    println!();
    println!("**Type:** {} | **File:** {}", tl(elem.frontmatter.element_type.as_ref()), elem.file_path);
    println!();

    // Outbound
    let out = outbound_refs(elem);
    if out.is_empty() {
        println!("## Outbound relationships");
        println!();
        println!("_(none)_");
        println!();
    } else {
        println!("## Outbound relationships");
        println!();
        println!("| Relationship | Target | Target Type |");
        println!("|---|---|---|");
        for (rel, target) in &out {
            // ADR-SYS-REPO-001 §6: a target that resolves only in a peer shows its type and
            // repo; checked before the local fuzzy fallback so it never guesses a local element.
            let peer = crate::peerview::peer_lookup(elements, resolver, vcfg, target);
            let ttype = match peer {
                Some(pe) => format!("{} {}", crate::peerview::type_of(&pe), crate::peerview::tag(&pe)),
                None => match resolve(elements, resolver, target) {
                    Some(e) => tl(e.frontmatter.element_type.as_ref()).to_string(),
                    None if rel == "implementedBy" && syscribe_model::config::is_external_source_ref(target) => "external".to_string(),
                    None => "(unresolved)".to_string(),
                },
            };
            println!("| {} | {} | {} |", rel, target, ttype);
        }
        println!();
    }

    // Inbound
    let target_qn = &elem.qualified_name;
    let target_id = elem.frontmatter.id.as_deref();
    let mut inbound: Vec<(String, String)> = Vec::new(); // (source_qname, rel)
    for other in elements {
        if std::ptr::eq(other, elem) { continue; }
        for (rel, tgt) in builtin_outbound_refs(other) {
            if &tgt == target_qn || target_id == Some(tgt.as_str()) {
                inbound.push((other.qualified_name.clone(), rel));
            }
        }
        // User-defined links arrive under the type's inverse (REQ-TRS-LINKTYPE-009).
        // Matched by resolution so an id- or qname-authored target both count.
        for (key, tgt) in custom_outbound_refs(other) {
            let hit = &tgt == target_qn
                || target_id == Some(tgt.as_str())
                || resolver.resolve_ref(elements, &tgt).is_some_and(|t| std::ptr::eq(t, elem));
            if hit {
                inbound.push((other.qualified_name.clone(), custom_inbound_label(&key)));
            }
        }
    }
    inbound.sort();
    inbound.dedup();

    if inbound.is_empty() {
        println!("## Inbound relationships");
        println!();
        println!("_(none)_");
        println!();
    } else {
        println!("## Inbound relationships");
        println!();
        println!("| Source | Relationship | Source Type |");
        println!("|---|---|---|");
        for (src, rel) in &inbound {
            let stype = resolver
                .get(elements, src)
                .map(|e| tl(e.frontmatter.element_type.as_ref()))
                .unwrap_or("?");
            println!("| {} | {} | {} |", src, rel, stype);
        }
        println!();
    }
}

// ── cmd: why ─────────────────────────────────────────────────────────────────

pub fn cmd_why(
    elements: &[RawElement],
    resolver: &Resolver,
    val: &ValidationResult,
    key: &str,
) {
    let Some(elem) = resolve(elements, resolver, key) else {
        eprintln!("Element not found: {key}");
        std::process::exit(1);
    };

    // REQ-TRS-LINKTYPE-006 — a `coverage = true` user-defined link extending
    // satisfies counts here too (reporting view; labelled `(via <type>)` below).
    let cov = syscribe_model::link_types::coverage_view(elements, &syscribe_model::link_types::active());
    let cov_elem = resolver.by_qname.get(&elem.qualified_name).and_then(|&i| cov.get(i)).unwrap_or(elem);
    // GH #330: an executable part exists because of what the architecture elements it
    // models satisfy.
    let modelled: Vec<&RawElement> = elem.frontmatter.models.iter().flatten().filter_map(|r| resolve(elements, resolver, r)).collect();
    let satisfies = match &cov_elem.frontmatter.satisfies {
        Some(v) if !v.is_empty() => v.clone(),
        _ if !modelled.is_empty() => {
            let mut v: Vec<String> = Vec::new();
            for m in &modelled {
                for r in m.frontmatter.satisfies.iter().flatten() {
                    if !v.contains(r) {
                        v.push(r.clone());
                    }
                }
            }
            v
        }
        _ => {
            println!("# Why: {}", elem.qualified_name);
            println!();
            println!("This element has no `satisfies` links.");
            return;
        }
    };

    println!("# Why: {}", elem.qualified_name);
    println!();
    println!("**Type:** {} · **Domain:** {}",
        tl(elem.frontmatter.element_type.as_ref()),
        elem.frontmatter.domain.as_deref().unwrap_or("—"));
    println!();

    let via_models = !modelled.is_empty() && cov_elem.frontmatter.satisfies.as_ref().is_none_or(|v| v.is_empty());
    if via_models {
        println!("## Models");
        println!();
        for m in &modelled {
            println!("- {} ({})", m.qualified_name, tl(m.frontmatter.element_type.as_ref()));
        }
        println!();
    }
    println!("{}", if via_models { "## Requirements of the modelled elements" } else { "## Satisfied requirements" });
    println!();
    println!("| ID | Title | Status | reqDomain | SIL | ASIL |");
    println!("|---|---|---|---|---|---|");
    let mut req_ids: Vec<String> = Vec::new();
    for req_ref in &satisfies {
        if let Some(req) = resolve(elements, resolver, req_ref) {
            let id = req.frontmatter.id.as_deref().unwrap_or(&req.qualified_name);
            let title = req.frontmatter.name.as_deref().unwrap_or("—");
            let status = req.frontmatter.status.as_deref().unwrap_or("—");
            let rd = req.frontmatter.req_domain.as_deref().unwrap_or("—");
            let sil = req.frontmatter.sil_level.map(|v| v.to_string()).unwrap_or("—".into());
            let asil = req.frontmatter.asil_level.as_deref().unwrap_or("—");
            let via = via_suffix(elements, resolver, elem, syscribe_model::link_types::BaseLink::Satisfies, req);
            println!("| {}{} | {} | {} | {} | {} | {} |", id, via, title, status, rd, sil, asil);
            req_ids.push(id.to_string());
        } else {
            println!("| {} | (not found) | — | — | — | — |", req_ref);
        }
    }
    println!();

    // Which TCs cover those requirements
    println!("{}", if via_models { "## Verification coverage (via the modelled elements' requirements)" } else { "## Verification coverage (via satisfied requirements)" });
    println!();
    let mut tcs: Vec<(String, String, String, String)> = Vec::new(); // (tc_id, name, level, req_id)
    for req_id in &req_ids {
        if let Some(verifiers) = val.verified_by.get(req_id.as_str()) {
            for tc_id in verifiers {
                if let Some(tc) = resolve(elements, resolver, tc_id) {
                    let name = tc.frontmatter.name.as_deref()
                        .unwrap_or_else(|| tc.qualified_name.split("::").last().unwrap_or("—"))
                        .to_string();
                    let level = tc.frontmatter.test_level.as_deref().unwrap_or("—").to_string();
                    tcs.push((tc_id.clone(), name, level, req_id.clone()));
                }
            }
        }
    }
    if tcs.is_empty() {
        println!("_(no test cases found for satisfied requirements)_");
    } else {
        tcs.sort_by_key(|(id, _, _, _)| id.clone());
        println!("| TC ID | Name | Level | Covers |");
        println!("|---|---|---|---|");
        for (tc_id, name, level, req_id) in &tcs {
            println!("| {} | {} | {} | {} |", tc_id, name, level, req_id);
        }
    }
    println!();
}

// ── cmd: who-verifies ────────────────────────────────────────────────────────

pub fn cmd_who_verifies(
    elements: &[RawElement],
    resolver: &Resolver,
    val: &ValidationResult,
    key: &str,
) {
    let Some(elem) = resolve(elements, resolver, key) else {
        eprintln!("Element not found: {key}");
        std::process::exit(1);
    };
    let id = elem.frontmatter.id.as_deref().unwrap_or(&elem.qualified_name);
    let title = elem.frontmatter.name.as_deref().unwrap_or("(no name)");

    println!("# Verification: {}", id);
    println!();
    println!("**Title:** {}", title);
    println!();

    // Budget analysis (REQ-TRS-BUD-007, GH #570): the budget roll-up verifies the requirement under the rule
    // `validate` applies (`budgets::verified_by_budget`); shown apart from the TestCases, which it is not.
    if elem.frontmatter.budget_checks.is_some() {
        let root = syscribe_model::vis::derive::context::model_root();
        let ev = syscribe_model::budgets::evaluate(elements, resolver, syscribe_model::budgets::project_margin(root.as_deref()));
        if let Some(b) = ev.for_requirement(id) {
            println!("**Budget analysis:** {}", b.verdict_text());
            for c in &b.checks {
                println!("- {}", c.describe());
            }
            println!();
        }
    }

    let verifiers = val.verified_by.get(id).cloned().unwrap_or_default();
    if verifiers.is_empty() {
        println!("No test cases verify this requirement.");
        return;
    }

    println!("| TC ID | Name | Level | Gherkin Scenarios | Status |");
    println!("|---|---|---|---|---|");
    let mut sorted = verifiers.clone();
    sorted.sort();
    for tc_id in &sorted {
        if let Some(tc) = resolve(elements, resolver, tc_id) {
            let name = tc.frontmatter.name.as_deref()
                .unwrap_or_else(|| tc.qualified_name.split("::").last().unwrap_or("—"));
            let level = tc.frontmatter.test_level.as_deref().unwrap_or("—");
            let scenarios = gherkin_count(&tc.doc);
            let status = tc.frontmatter.status.as_deref().unwrap_or("—");
            // REQ-TRS-LINKTYPE-006 — `verifiedBy` already credits `coverage = true`
            // extending links; label them.
            let via = via_suffix(elements, resolver, tc, syscribe_model::link_types::BaseLink::Verifies, elem);
            println!("| {}{} | {} | {} | {} | {} |", tc_id, via, name, level, scenarios, status);
        } else {
            println!("| {} | (not found) | — | — | — |", tc_id);
        }
    }
    println!();
}

// ── cmd: refs ────────────────────────────────────────────────────────────────

/// `refs REQ-X#slug` / `REQ-X#5` / `PI-Y#Q3` (GH #453): the elements citing that item or
/// question in prose. `true` when `key` was such a reference (handled).
fn refs_item(elements: &[RawElement], resolver: &Resolver, key: &str) -> bool {
    use syscribe_model::req_items as ri;
    // Checked before the (fuzzy) element lookup, which would otherwise guess an element.
    if resolver.resolve_ref(elements, key).is_some() {
        return false;
    }
    let Some((elem_part, part)) = ri::parse_ref(key) else { return false };
    let Some(t) = ri::resolve_elem(elements, resolver, &elem_part) else { return false };
    println!("# References to: {}{}", t.qualified_name, part.suffix());
    println!();
    if let Err(why) = ri::lookup(t, &part) {
        println!("Note: {why}");
        println!();
    }
    let cs = ri::citers_of(elements, resolver, &t.qualified_name, Some(&part));
    if cs.is_empty() {
        println!("No elements cite `{key}`.");
        return true;
    }
    print_citers(&cs);
    true
}

fn print_citers(cs: &[syscribe_model::req_items::Citer<'_>]) {
    println!("| Source | Cites | Type | Line |");
    println!("|---|---|---|---|");
    for c in cs {
        println!(
            "| {} | {} | {} | {} |",
            c.source.frontmatter.id.as_deref().unwrap_or(&c.source.qualified_name),
            c.citation.raw,
            tl(c.source.frontmatter.element_type.as_ref()),
            c.citation.line + 1
        );
    }
    println!();
    println!("{} citation(s)", cs.len());
    println!();
}

/// `refs Elem.attr` (GH #452): the value of one attribute, every `{{Elem.attr}}` use, every
/// literal copy of the current value and every stale copy of a previous value in the elements
/// that link to `Elem`. `false` when `key` is not such a reference (the caller falls back to the
/// element listing).
pub fn refs_value(elements: &[RawElement], resolver: &Resolver, model_root: &std::path::Path, key: &str, json: bool, full_model: &[RawElement], config: Option<&str>) -> bool {
    use syscribe_model::value_refs as vr;
    let key = key.trim().trim_start_matches("{{").trim_end_matches("}}").trim();
    // Only an `<elem>.<attr>` shape (no path separators) is a value key; an exact id / qualified
    // name always wins. Never the fuzzy element lookup.
    let shape = regex::Regex::new(r"^[A-Za-z_][A-Za-z0-9_\-:]*\.[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*$").unwrap();
    if !shape.is_match(key) || syscribe_model::req_items::resolve_elem(elements, resolver, key).is_some() {
        return false;
    }
    let Some((elem_part, path)) = key.split_once('.') else { return false };
    let t = match vr::resolve_element(elements, resolver, elem_part) {
        // `refs FEAT-X.param` stays the element listing (feature parameters are placeholders).
        vr::ElemMatch::Found(t) if t.frontmatter.element_type == Some(ElementType::FeatureDef) => return false,
        vr::ElemMatch::Found(t) => t,
        vr::ElemMatch::Ambiguous(c) => {
            eprintln!("refs {key}: {}", vr::ambiguous_message(elem_part, &c));
            std::process::exit(1);
        }
        vr::ElemMatch::None
            if elements.iter().any(|e| {
                e.frontmatter.implemented_by.iter().flatten().chain(e.frontmatter.source_file.iter()).any(|p| p.ends_with(key))
            }) =>
        {
            return false; // a source file name such as `main.rs` (the implementedBy listing)
        }
        vr::ElemMatch::None => {
            eprintln!(
                "refs {key}: element `{elem_part}` does not resolve (by stable id, qualified name or basic name); `{key}` is read as an attribute value reference <Elem>.<attr>"
            );
            std::process::exit(1);
        }
    };
    let children = vr::ChildIndex::new(elements);
    let attrs = vr::attributes_of(elements, resolver, &children, t);
    let Some(attr) = vr::lookup(&attrs, path).cloned() else {
        eprintln!("{} has no attribute `{path}` — attributes with a value: {}", vr::label(t), vr::available(&attrs).join(", "));
        std::process::exit(1);
    };
    // GH #601 (REQ-TRS-VARVAL-006 #refs): every alternative of a gated group, and the parameter a bound value reads.
    let alts: Vec<vr::Attr> = {
        let a: Vec<vr::Attr> = vr::alternatives(&attrs, &attr.path).into_iter().cloned().collect();
        if a.is_empty() && (attr.bound.is_some() || attr.when.is_some()) { vec![attr.clone()] } else { a }
    };
    let bound_to = |a: &vr::Attr| a.bound.as_deref().map(|b| b.trim_start_matches('{').trim_end_matches('}').trim().to_string());
    // GH #612 (REQ-TRS-BT-044 #refs): the bound parameter's window; under `--config` the entry's derived binding.
    let window_of = |a: &vr::Attr| -> Option<String> {
        let ph = syscribe_model::placeholders::parse_whole(a.bound.as_deref()?)?;
        syscribe_model::placeholders::param_window(elements, resolver, &ph.feature, &ph.param).map(|w| w.describe())
    };
    let bound_text = |a: &vr::Attr| bound_to(a).map(|p| match window_of(a) {
        Some(w) => format!("{p} [{w}]"),
        None => p,
    });
    let entry_bs = config.map(|c| entry_bindings(full_model, c, &t.qualified_name)).unwrap_or_default();
    let binding_of = |a: &vr::Attr| entry_bs.iter().find(|b| b.path == a.path && b.when == a.when);
    let marked = |a: &vr::Attr, v: String| -> String {
        match binding_of(a).and_then(|b| b.value_mark()) {
            Some(m) => format!("{v} {m}"),
            None => v,
        }
    };
    let tlabel = vr::label(t);
    let full_key = format!("{tlabel}.{}", attr.path);
    let full = full_key.clone();

    // Uses: `{{…}}` references resolving to this attribute.
    let mut uses: Vec<(&RawElement, usize, String)> = Vec::new();
    for e in elements {
        for r in vr::scan(&e.doc) {
            if let Some((elem, path)) = vr::resolve(elements, resolver, &children, &r).target() {
                if std::ptr::eq(elem, t) && path == attr.path {
                    uses.push((e, r.line + 1, r.raw.clone()));
                }
            }
        }
        // GH #590: a state machine's expressions read the value too (line 0: the machine's frontmatter)
        for text in vr::machine_strings(&e.frontmatter) {
            for r in vr::scan(text) {
                if let Some((elem, path)) = vr::resolve(elements, resolver, &children, &r).target() {
                    if std::ptr::eq(elem, t) && path == attr.path && !uses.iter().any(|(u, l, raw)| std::ptr::eq(*u, e) && *l == 0 && *raw == r.raw) {
                        uses.push((e, 0, r.raw.clone()));
                    }
                }
            }
        }
    }
    // Literal and stale copies in the elements that link to `t`.
    let limit = syscribe_model::agent_policy::load(model_root).map(|p| p.audit_limit).unwrap_or(syscribe_model::amendments::HISTORY_LIMIT);
    let mut history = vr::History::new(Some(model_root), limit);
    let mut cache = std::collections::HashMap::new();
    let mut copies: Vec<(&RawElement, vr::Copy)> = Vec::new();
    let mut stale: Vec<(&RawElement, vr::Copy)> = Vec::new();
    for e in elements {
        if std::ptr::eq(e, t) || e.doc.is_empty() {
            continue;
        }
        if !vr::linked_targets(elements, resolver, e).iter().any(|x| std::ptr::eq(*x, t)) {
            continue;
        }
        let (cur, st) = vr::copies_in(elements, resolver, &children, &e.doc, &[t], &mut cache, Some(&mut history));
        copies.extend(cur.into_iter().filter(|c| c.attr.path == attr.path).map(|c| (e, c)));
        stale.extend(st.into_iter().filter(|c| c.attr.path == attr.path).map(|c| (e, c)));
    }
    let who = |e: &RawElement| vr::label(e);
    // GH #530: uses in the external documents `[documents] paths` names.
    let doc_uses = crate::docrender::uses_in_documents(elements, model_root, &tlabel, &attr.path);
    // GH #585: the knockout grade (the cheap checks, raised by a fresh `knockout --record` entry).
    // On the base model an alternative group has one subject per alternative (GH #601): `ko_line` is the first.
    let ko_lines = knockout_lines(full_model, model_root, &full_key);
    let ko_line = ko_lines.first().cloned();
    if json {
        let v = serde_json::json!({
            "knockout": ko_line.as_ref().map(|l| serde_json::json!({"grade": l.grade, "lens": l.lens, "source": l.source})),
            "documentUses": doc_uses.iter().map(|u| serde_json::json!({"file": u.file, "line": u.line, "raw": u.raw})).collect::<Vec<_>>(),
            "attribute": full,
            "element": tlabel,
            "path": attr.path,
            "value": attr.value,
            "unit": attr.unit,
            "file": attr.file,
            "alternatives": alts.iter().map(|a| {
                let mut x = serde_json::json!({"value": a.value, "unit": a.unit, "when": a.when, "boundTo": bound_to(a)});
                if let Some(w) = window_of(a) {
                    x["window"] = serde_json::json!(w);
                }
                if let Some(b) = binding_of(a) {
                    x["binding"] = b.binding_json();
                }
                x
            }).collect::<Vec<_>>(),
            "uses": uses.iter().map(|(e, line, raw)| serde_json::json!({"element": who(e), "file": e.file_path, "line": line, "raw": raw, "in": if *line == 0 { "machine" } else { "body" }})).collect::<Vec<_>>(),
            "copies": copies.iter().map(|(e, c)| serde_json::json!({"element": who(e), "file": e.file_path, "line": c.literal.line + 1, "literal": c.literal.text})).collect::<Vec<_>>(),
            "stale": stale.iter().map(|(e, c)| {
                let (pv, sha) = c.previous.clone().unwrap_or_default();
                serde_json::json!({"element": who(e), "file": e.file_path, "line": c.literal.line + 1, "literal": c.literal.text, "previous": pv, "commit": sha, "status": e.frontmatter.status})
            }).collect::<Vec<_>>(),
        });
        let mut v = v;
        if ko_lines.len() > 1 {
            v["knockoutAlternatives"] = serde_json::json!(ko_lines.iter().map(|l| serde_json::json!({"subject": l.subject, "grade": l.grade, "lens": l.lens, "source": l.source})).collect::<Vec<_>>());
        }
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return true;
    }
    println!("# Value references to: {full}");
    println!();
    if alts.len() > 1 {
        println!("Value: variant-dependent, {} alternatives ({})", alts.len(), attr.file);
        for a in &alts {
            let v = match bound_text(a) {
                Some(p) => format!("bound to {p}"),
                None => marked(a, a.rendered().unwrap_or_else(|| "(no scalar value)".into())),
            };
            let when_mark = binding_of(a).and_then(|b| b.when_mark()).map(|m| format!(" {m}")).unwrap_or_default();
            println!("- {v} {}{when_mark}", a.when.as_deref().map(|w| format!("when {w}")).unwrap_or_else(|| "(ungated)".into()));
        }
        println!("Without --config a reference to it is left as written; `--config <CONF>` reads the product's value.");
    } else if let Some(p) = bound_text(&attr) {
        println!("Value: bound to {p}{} ({})", attr.when.as_deref().map(|w| format!(" when {w}")).unwrap_or_default(), attr.file);
        println!("Without --config a reference to it is left as written; `--config <CONF>` reads the product's value.");
    } else {
        let when_mark = binding_of(&attr).and_then(|b| b.when_mark()).map(|m| format!(" {m}")).unwrap_or_default();
        println!(
            "Value: {}{}{when_mark} ({})",
            marked(&attr, attr.rendered().unwrap_or_else(|| "(no scalar value)".into())),
            attr.when.as_deref().map(|w| format!(" when {w}")).unwrap_or_default(),
            attr.file
        );
    }
    for l in ko_lines.iter().filter(|_| ko_lines.len() > 1) {
        println!(
            "Knockout: {} {} in {} ({})",
            l.subject,
            l.grade.label(),
            if l.lens == syscribe_model::knockout::BASE_LENS { "the base model".to_string() } else { l.lens.clone() },
            if l.source == "record" { "recorded by `knockout --record`, still fresh" } else { "constraint, budget and parameter-constraint checks; run `knockout` for scenarios" }
        );
    }
    if let Some(l) = ko_line.as_ref().filter(|_| ko_lines.len() <= 1) {
        println!(
            "Knockout: {} in {} ({})",
            l.grade.label(),
            if l.lens == syscribe_model::knockout::BASE_LENS { "the base model".to_string() } else { l.lens.clone() },
            if l.source == "record" { "recorded by `knockout --record`, still fresh" } else { "constraint, budget and parameter-constraint checks; run `knockout` for scenarios" }
        );
    }
    if attr.number().is_none() {
        println!();
        println!("Note: the value is not a plain number, so literal copies are not searched.");
    } else if attr.number().is_some_and(vr::is_noise) {
        println!();
        println!("Note: the value is below {} or reads as a year, so literal copies are not searched.", vr::MIN_LITERAL);
    }
    println!();
    println!("## Uses ({{{{{full}}}}})");
    println!();
    if uses.is_empty() {
        println!("None.");
    } else {
        println!("| Element | Type | Line |");
        println!("|---|---|---|");
        for (e, line, _) in &uses {
            let at = if *line == 0 { "state machine".to_string() } else { line.to_string() };
            println!("| {} | {} | {at} |", who(e), tl(e.frontmatter.element_type.as_ref()));
        }
    }
    if !doc_uses.is_empty() {
        println!();
        println!("## Uses in documents");
        println!();
        println!("| File | Line | Reference |");
        println!("|---|---|---|");
        for u in &doc_uses {
            println!("| {} | {} | `{}` |", u.file, u.line, u.raw);
        }
    }
    println!();
    println!("## Literal copies of the current value");
    println!();
    if copies.is_empty() {
        println!("None.");
    } else {
        println!("| Element | Type | Line | Literal |");
        println!("|---|---|---|---|");
        for (e, c) in &copies {
            println!("| {} | {} | {} | {} |", who(e), tl(e.frontmatter.element_type.as_ref()), c.literal.line + 1, c.literal.text);
        }
        println!();
        println!("Replace each with `{{{{{full}}}}}`.");
    }
    println!();
    println!("## Stale copies of previous values");
    println!();
    if stale.is_empty() {
        println!("None.");
    } else {
        println!("| Element | Type | Status | Line | Literal | Previous value | Commit |");
        println!("|---|---|---|---|---|---|---|");
        for (e, c) in &stale {
            let (pv, sha) = c.previous.clone().unwrap_or_default();
            println!(
                "| {} | {} | {} | {} | {} | {pv} | {} |",
                who(e),
                tl(e.frontmatter.element_type.as_ref()),
                e.frontmatter.status.as_deref().unwrap_or("-"),
                c.literal.line + 1,
                c.literal.text,
                &sha[..sha.len().min(10)]
            );
        }
    }
    println!();
    true
}

/// The values a requirement and its verifying TestCases cite as `{{X.y}}`, with their knockout grades in
/// the current lens (GH #585, REQ-TRS-KNOCKOUT-010). Shown, never a change of verdict.
pub(crate) fn knockout_grades_for(view: &[RawElement], full: &[RawElement], model_root: &std::path::Path, req: &RawElement, verifiers: &[String]) -> Vec<syscribe_model::knockout::GradeLine> {
    let vres = Resolver::new(view);
    let mut keys = syscribe_model::knockout::cited_keys(view, &vres, req);
    for v in verifiers {
        if let Some(tc) = vres.resolve_ref(view, v) {
            for k in syscribe_model::knockout::cited_keys(view, &vres, tc) {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
        }
    }
    let near = syscribe_model::req_items::ReferencesConfig::load(model_root).knockout_ring_near;
    let cfg = syscribe_model::projection::current_config();
    syscribe_model::knockout::grades(full, model_root, cfg.as_deref(), &keys, near)
}

/// `trace`'s knockout section (GH #585).
pub fn trace_knockout(view: &[RawElement], full: &[RawElement], val: &ValidationResult, key: &str, model_root: &std::path::Path) {
    let resolver = Resolver::new(view);
    let Some(e) = resolve(view, &resolver, key) else { return };
    if e.frontmatter.element_type != Some(ElementType::Requirement) {
        return;
    }
    let id = e.frontmatter.id.as_deref().unwrap_or(&e.qualified_name);
    let verifiers = val.verified_by.get(id).cloned().unwrap_or_default();
    let lines = knockout_grades_for(view, full, model_root, e, &verifiers);
    if lines.is_empty() {
        return;
    }
    println!("## Knockout grades of cited values");
    println!();
    println!("Values this requirement and its verifying TestCases cite as `{{{{X.y}}}}`, graded by `syscribe knockout`. Shown for information; they do not change the verdict.");
    println!();
    println!("| Value | Lens | Grade | Source |");
    println!("|---|---|---|---|");
    for l in &lines {
        println!("| {} | {} | {} | {} |", l.subject, l.lens, l.grade.label(), if l.source == "record" { "fresh record" } else { "checks" });
    }
    println!();
}

/// The knockout grade of one subject in the current lens (GH #585).
/// The knockout grades of `key`: one, or one per alternative of a gated group on the base model (GH #601).
pub(crate) fn knockout_lines(elements: &[RawElement], model_root: &std::path::Path, key: &str) -> Vec<syscribe_model::knockout::GradeLine> {
    let near = syscribe_model::req_items::ReferencesConfig::load(model_root).knockout_ring_near;
    let cfg = syscribe_model::projection::current_config();
    syscribe_model::knockout::grades(elements, model_root, cfg.as_deref(), &[key.to_string()], near)
}

pub fn cmd_refs(elements: &[RawElement], resolver: &Resolver, key: &str) {
    if refs_item(elements, resolver, key) {
        return;
    }
    let Some(elem) = resolve(elements, resolver, key) else {
        // The key is not an element qname/id. It may be a raw reference target —
        // e.g. an implementedBy source path or sourceFile. Report the model
        // elements that point at it. Paths are matched by exact value and by
        // path-prefix (a directory key matches files beneath it). Location
        // prefixes/schemes (`repo:`, `model:`, `file://`, `scheme://`) are
        // stripped on both sides so `refs firmware/x` finds `repo:firmware/x`.
        let bare = |s: &str| -> String {
            let s = s.trim();
            let s = if let Some(end) = s.find("://") {
                // file://path or scheme://host/path — keep the part after "://"
                &s[end + 3..]
            } else if let Some(rest) = s.strip_prefix("repo:") {
                rest
            } else if let Some(rest) = s.strip_prefix("model:") {
                rest
            } else {
                s
            };
            s.trim_start_matches('/').trim_end_matches('/').to_string()
        };
        let needle = bare(key);
        let mut rows: Vec<(String, String, String)> = Vec::new();
        for other in elements {
            for (rel, tgt) in outbound_refs(other) {
                let t = bare(&tgt);
                if t == needle || t.starts_with(&format!("{needle}/")) {
                    let stype = tl(other.frontmatter.element_type.as_ref()).to_string();
                    rows.push((other.qualified_name.clone(), rel, stype));
                }
            }
        }
        rows.sort();
        rows.dedup();
        println!("# References to: {key}");
        println!();
        if rows.is_empty() {
            println!("No elements reference `{key}`.");
            return;
        }
        println!("| Source | Relationship | Type |");
        println!("|---|---|---|");
        for (src, rel, stype) in &rows {
            println!("| {} | {} | {} |", src, rel, stype);
        }
        println!();
        println!("{} reference(s)", rows.len());
        return;
    };
    let target_qn = &elem.qualified_name;
    let target_id = elem.frontmatter.id.as_deref();

    println!("# References to: {}", target_qn);
    println!();

    let mut rows: Vec<(String, String, String)> = Vec::new(); // (source_qname, rel, source_type)
    for other in elements {
        if std::ptr::eq(other, elem) { continue; }
        let tagged = syscribe_model::tagged_values::reference_values(elements, resolver, other);
        for (rel, tgt) in outbound_refs(other).into_iter().chain(tagged) {
            if &tgt == target_qn || target_id == Some(tgt.as_str()) {
                let stype = tl(other.frontmatter.element_type.as_ref()).to_string();
                rows.push((other.qualified_name.clone(), rel, stype));
            }
        }
    }
    rows.sort();
    rows.dedup();

    // Computed inbound for a Configuration target: the TestCases that run in it,
    // i.e. whose appliesWhen is satisfied by this configuration's selections
    // (configuration-agnostic TestCases — no appliesWhen — run in every config).
    let mut runs_in: Vec<String> = Vec::new();
    if elem.frontmatter.element_type.as_ref() == Some(&ElementType::Configuration) {
        let feat_alias = syscribe_model::variability::feature_id_to_qname(elements);
        let sel = syscribe_model::variability::canon_selection(
            &elem.frontmatter.feature_selections(),
            &feat_alias,
        );
        let selected = |q: &str| sel.get(q).copied().unwrap_or(false);
        for other in elements {
            if other.frontmatter.element_type.as_ref() != Some(&ElementType::TestCase) {
                continue;
            }
            let runs = match other
                .frontmatter
                .applies_when
                .as_ref()
                .and_then(|aw| syscribe_model::variability::applies_when_expr(aw).ok().flatten())
                .map(|e| {
                    e.canonicalize(&|q: &str| {
                        syscribe_model::variability::canon_feature_ref(q, &feat_alias)
                    })
                }) {
                None => true,
                Some(expr) => expr.eval(&selected),
            };
            if runs {
                runs_in.push(
                    other
                        .frontmatter
                        .id
                        .clone()
                        .unwrap_or_else(|| other.qualified_name.clone()),
                );
            }
        }
        runs_in.sort();
    }

    // Item / question citations in prose (GH #453).
    let item_citers = syscribe_model::req_items::citers_of(elements, resolver, target_qn, None);

    if rows.is_empty() && runs_in.is_empty() && item_citers.is_empty() {
        println!("No elements reference `{}`.", target_qn);
        return;
    }

    if !rows.is_empty() {
        println!("| Source | Relationship | Type |");
        println!("|---|---|---|");
        for (src, rel, stype) in &rows {
            println!("| {} | {} | {} |", src, rel, stype);
        }
        println!();
        println!("{} reference(s)", rows.len());
        println!();
    }

    if !item_citers.is_empty() {
        println!("## Item and question citations");
        println!();
        print_citers(&item_citers);
    }

    if !runs_in.is_empty() {
        println!("## TestCases running in this configuration");
        println!();
        for id in &runs_in {
            println!("- {}", id);
        }
        println!();
    }
}

// ── help ─────────────────────────────────────────────────────────────────────

/// CI severity-gating options for `validate` (issue #3).
///
/// Controls which warning conditions cause a non-zero exit, on top of the
/// always-fatal `Error` findings.
#[derive(Debug, Clone, Default)]
pub struct GateOptions {
    /// Warning codes to treat as gate failures (e.g. `W004`, `W009`).
    pub deny: std::collections::HashSet<String>,
    /// Fail if the number of warnings exceeds this threshold.
    pub max_warnings: Option<usize>,
    /// Treat every warning as a gate failure.
    pub warnings_as_errors: bool,
    /// `--summary`: print finding counts per code instead of each finding (GH #245).
    pub summary: bool,
    /// `--new-since <rev>`: gate only findings absent at this git revision (GH #431).
    pub new_since: Option<String>,
    /// `--baseline-file <file>`: gate only findings absent from this saved list (GH #431).
    pub baseline_file: Option<std::path::PathBuf>,
    /// `--write-baseline <file>`: save the current findings as an accepted list (GH #431).
    pub write_baseline: Option<std::path::PathBuf>,
}

impl GateOptions {
    /// Returns the findings that trip the gate. Warnings are gated by `--deny` (or
    /// all of them under `--warnings-as-errors`); informational findings are gated
    /// only when their code is explicitly listed in `--deny`.
    fn denied<'a>(
        &self,
        warnings: &[&'a syscribe_model::validator::Finding],
        infos: &[&'a syscribe_model::validator::Finding],
    ) -> Vec<&'a syscribe_model::validator::Finding> {
        let mut out: Vec<&syscribe_model::validator::Finding> = if self.warnings_as_errors {
            warnings.to_vec()
        } else {
            warnings.iter().filter(|f| self.deny.contains(f.code)).copied().collect()
        };
        out.extend(infos.iter().filter(|f| self.deny.contains(f.code)).copied());
        out
    }
}

/// Whether `elem` matches all scope fields declared on `profile` (REQ-TRS-OUT-012).
/// `sil` uses the same matching as `list --sil` (silLevel stringified OR asilLevel);
/// `status` is exact; `tag` is membership in `tags:`.
fn profile_scope_matches(profile: &syscribe_model::config::Profile, elem: &RawElement) -> bool {
    if let Some(sil) = &profile.sil {
        let hit = elem.frontmatter.sil_level.is_some_and(|n| n.to_string() == *sil)
            || elem.frontmatter.asil_level.as_deref() == Some(sil.as_str());
        if !hit {
            return false;
        }
    }
    if let Some(status) = &profile.status {
        if elem.frontmatter.status.as_deref() != Some(status.as_str()) {
            return false;
        }
    }
    if let Some(tag) = &profile.tag {
        let hit = elem
            .frontmatter
            .tags
            .as_ref()
            .is_some_and(|ts| ts.iter().any(|t| t == tag));
        if !hit {
            return false;
        }
    }
    true
}

/// Findings promoted to gate failures by a named `profile` (issue #18).
///
/// A finding is promoted when its code is in `profile.promote` AND (the profile
/// is unscoped, OR the element whose `file_path == finding.file` matches all the
/// profile's scope fields). A finding whose file maps to no element is not
/// promoted when any scope field is set.
pub fn profile_promoted<'a>(
    profile: &syscribe_model::config::Profile,
    elements: &[RawElement],
    findings: &[&'a syscribe_model::validator::Finding],
) -> Vec<&'a syscribe_model::validator::Finding> {
    let promote: std::collections::HashSet<&str> =
        profile.promote.iter().map(|s| s.as_str()).collect();
    findings
        .iter()
        .filter(|f| promote.contains(f.code))
        .filter(|f| {
            if profile.is_unscoped() {
                return true;
            }
            elements
                .iter()
                .find(|e| e.file_path == f.file)
                .is_some_and(|e| profile_scope_matches(profile, e))
        })
        .copied()
        .collect()
}

/// `feature-check`: holistic feature-model validation (§9), separate from the
/// per-element `validate` pass. With `--deep`, additionally runs the solver-backed
/// analyses (void/dead/core/false-optional/configuration-validity). Exit `0` when
/// there are no error-severity findings, `1` otherwise. Dormant (exit 0 with a
/// notice) when no FeatureDef.
#[allow(clippy::too_many_arguments)]
pub fn cmd_feature_check(
    elements: &[RawElement],
    config: &syscribe_model::config::ValidateConfig,
    resolver: &Resolver,
    json: bool,
    deep: bool,
    count: bool,
    enumerate: bool,
    prove: Option<&str>,
    gate: &GateOptions,
) {
    use syscribe_model::feature_model;
    use syscribe_model::feature_model::EnumOutcome;
    use syscribe_model::validator::Severity;

    if !feature_model::has_feature_model(elements) {
        if json {
            println!("[]");
        } else {
            println!("No feature model present — nothing to check.");
        }
        return;
    }

    // A lower-tier constraint target is judged against the consolidated selections (ADR-SYS-HPLE-002).
    let cross = syscribe_model::cross_tier::CrossTier::build(elements, config);
    let mut findings = feature_model::check_feature_model_with(elements, &cross);
    // Parameter-binding validation (E203–E206/E222/W017) is shared with `validate`
    // so a product line checked holistically also gets range/binding enforcement
    // (GH #14), including the HPLE transitive-lookup extension (REQ-TRS-HPLE-002).
    findings.extend(syscribe_model::validator::parameter_binding_findings(elements, config, resolver));
    let deep_rep = if deep {
        Some(feature_model::check_feature_model_deep_with(elements, &cross))
    } else {
        None
    };
    let variants = if count || enumerate {
        Some(feature_model::enumerate_variants(elements, feature_model::MAX_ENUM))
    } else {
        None
    };
    // --prove: emit DIMACS CNF of each UNSAT finding (externally re-checkable).
    let proofs: Option<Vec<String>> = prove.map(|dir| {
        feature_model::write_proofs(elements, std::path::Path::new(dir)).unwrap_or_default()
    });
    if let Some(r) = &deep_rep {
        findings.extend(r.findings.iter().cloned());
    }
    let has_error = findings.iter().any(|f| f.severity == Severity::Error);

    // Gate evaluation (REQ-TRS-DISC-006): warnings (e.g. W024) gateable via --deny.
    let warn_refs: Vec<&syscribe_model::validator::Finding> = findings.iter().filter(|f| f.severity == Severity::Warning).collect();
    let info_refs: Vec<&syscribe_model::validator::Finding> = findings.iter().filter(|f| f.severity == Severity::Info).collect();
    let denied = gate.denied(&warn_refs, &info_refs);
    let over_max = gate.max_warnings.is_some_and(|m| warn_refs.len() > m);
    let gate_tripped = !denied.is_empty() || over_max;

    let sev = |s: &Severity| match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    };

    if json {
        let items: Vec<serde_json::Value> = findings
            .iter()
            .map(|f| {
                serde_json::json!({
                    "code": f.code,
                    "severity": sev(&f.severity),
                    "file": f.file,
                    "message": f.message,
                })
            })
            .collect();
        let mut doc = serde_json::Map::new();
        doc.insert("schemaVersion".into(), serde_json::json!("1.0"));
        doc.insert("findings".into(), serde_json::json!(items));
        if let Some(r) = &deep_rep {
            doc.insert("void".into(), serde_json::json!(r.void));
            doc.insert("deadFeatures".into(), serde_json::json!(r.dead));
            doc.insert("coreFeatures".into(), serde_json::json!(r.core));
            doc.insert("falseOptionalFeatures".into(), serde_json::json!(r.false_optional));
            doc.insert("invalidConfigurations".into(), serde_json::json!(r.invalid_configs));
            doc.insert("diagnoses".into(), serde_json::json!(r.diagnoses));
            if let Some(reason) = &r.skipped {
                doc.insert("deepSkipped".into(), serde_json::json!(reason));
            }
        }
        if let Some(v) = &variants {
            match v {
                EnumOutcome::Variants { configs, truncated } => {
                    if *truncated {
                        doc.insert("variantCount".into(), serde_json::json!({ "atLeast": configs.len() }));
                    } else {
                        doc.insert("variantCount".into(), serde_json::json!(configs.len()));
                    }
                    if enumerate {
                        doc.insert("variants".into(), serde_json::json!(configs));
                    }
                }
                EnumOutcome::Skipped(reason) => {
                    doc.insert("variantSkipped".into(), serde_json::json!(reason));
                }
                EnumOutcome::Dormant => {}
            }
        }
        if let Some(p) = &proofs {
            doc.insert("proofs".into(), serde_json::json!(p));
        }
        println!("{}", serde_json::to_string_pretty(&serde_json::Value::Object(doc)).unwrap());
    } else {
        if findings.is_empty() {
            println!("Feature model OK — 0 findings.");
        } else {
            println!("# Feature Model Check");
            println!();
            if gate.summary {
                // `--summary`: counts per code and severity instead of each finding (as `validate --summary`).
                let mut counts: std::collections::BTreeMap<(&str, &str), usize> = std::collections::BTreeMap::new();
                for f in &findings {
                    let sev = match f.severity {
                        Severity::Error => "error",
                        Severity::Warning => "warning",
                        Severity::Info => "info",
                    };
                    *counts.entry((f.code, sev)).or_insert(0) += 1;
                }
                println!("| Code | Severity | Count |");
                println!("|---|---|---|");
                for ((c, sv), n) in &counts {
                    println!("| {c} | {sv} | {n} |");
                }
            } else {
                println!("| Code | File | Message |");
                println!("|---|---|---|");
                for f in &findings {
                    println!("| {} | {} | {} |", f.code, f.file, f.message);
                }
            }
            println!();
            let errs = findings.iter().filter(|f| f.severity == Severity::Error).count();
            let warns = findings.iter().filter(|f| f.severity == Severity::Warning).count();
            println!("{} error(s), {} warning(s)", errs, warns);
        }
        if let Some(r) = &deep_rep {
            println!();
            println!("## Deep analysis");
            if let Some(reason) = &r.skipped {
                println!("{}", reason);
            } else {
                println!("- void model: {}", r.void);
                println!("- dead features: {}", if r.dead.is_empty() { "none".into() } else { r.dead.join(", ") });
                println!("- core features: {}", if r.core.is_empty() { "none".into() } else { r.core.join(", ") });
                println!("- false-optional: {}", if r.false_optional.is_empty() { "none".into() } else { r.false_optional.join(", ") });
                println!("- invalid configurations: {}", if r.invalid_configs.is_empty() { "none".into() } else { r.invalid_configs.join(", ") });
                if !r.diagnoses.is_empty() {
                    let opts: Vec<String> = r.diagnoses.iter().map(|m| format!("relax {{{}}}", m.join(", "))).collect();
                    println!("- diagnoses (fixes): {}", opts.join(" | "));
                }
                println!("(deep analysis covers the Boolean feature layer only; parameter satisfiability is not checked)");
            }
        }
        if let Some(v) = &variants {
            println!();
            match v {
                EnumOutcome::Variants { configs, truncated } => {
                    if *truncated {
                        println!("Valid configurations: ≥ {} (truncated)", configs.len());
                    } else {
                        println!("Valid configurations: {}", configs.len());
                    }
                    if enumerate {
                        for (i, c) in configs.iter().enumerate() {
                            println!("  {}. {}", i + 1, if c.is_empty() { "(none)".into() } else { c.join(", ") });
                        }
                    }
                }
                EnumOutcome::Skipped(reason) => println!("{}", reason),
                EnumOutcome::Dormant => {}
            }
        }
        if let Some(p) = &proofs {
            println!();
            if p.is_empty() {
                println!("Proofs: none written (no UNSAT findings, or dormant/over-limit).");
            } else {
                println!("Proofs (DIMACS CNF, externally re-checkable as UNSAT): {}", p.join(", "));
            }
        }
    }

    if has_error {
        std::process::exit(1);
    }
    if gate_tripped {
        if !json {
            for line in gate_report_lines(&denied, over_max, warn_refs.len(), gate) {
                println!("{}", line);
            }
        }
        std::process::exit(2);
    }
}

/// The binding stage and the effective parameter values of a Configuration, each with
/// where it came from and the stage it was bound at (REQ-TRS-BT-021/022).
fn print_config_provenance(p: &syscribe_model::provenance::ConfigProvenance, declared_stage: Option<&str>) {
    if let Some(st) = declared_stage {
        let note = if p.stage.is_none() { " (not a stage of the vocabulary — E751)" } else { "" };
        println!();
        println!("**bindingStage:** {st}{note}");
    }
    if p.parameters.is_empty() {
        return;
    }
    println!();
    println!("## Parameter values");
    println!();
    println!("| Parameter | Value | Source | Stage |");
    println!("|---|---|---|---|");
    for q in &p.parameters {
        let v = match &q.value {
            serde_yaml::Value::String(s) => s.clone(),
            other => serde_yaml::to_string(other).unwrap_or_default().trim().to_string(),
        };
        println!("| {} | {} | {} | {} |", q.key, v, q.source.describe(), q.stage.as_deref().unwrap_or("—"));
    }
}

/// Provenance of the Configuration `conf` names (by id or qualified name), if there is one.
fn provenance_for(elements: &[RawElement], conf: &str) -> Option<syscribe_model::provenance::ConfigProvenance> {
    let idx = elements.iter().position(|e| {
        e.frontmatter.element_type.as_ref() == Some(&ElementType::Configuration)
            && (e.frontmatter.id.as_deref() == Some(conf) || e.qualified_name == conf)
    })?;
    Some(syscribe_model::provenance::provenance(elements, idx))
}

/// `configure <Configuration>`: assisted configuration (REQ-TRS-FMA-008, REQ-TRS-CFGVAL-010).
/// Reads the Configuration's effective selection as `validate` does (the features it leaves open
/// are open, every other absent one deselected) — or, with `open`, every feature it does not name
/// as open — and reports satisfiability + forced/free features and each selection's source. Exit
/// `1` if the selection is contradictory; dormant (exit 0) with no feature model.
pub fn cmd_configure(elements: &[RawElement], conf: &str, json: bool, stage: Option<&str>, open: bool) {
    use syscribe_model::feature_model::{configure, configure_open, ConfigureOutcome};
    // REQ-TRS-BT-018: `--stage S` restricts the reported choices to features whose binding
    // window contains S (a feature with no window is unrestricted).
    let stage_bt = match stage {
        None => None,
        Some(s) => match syscribe_model::binding_time::BindingTime::parse(s) {
            Some(bt) => Some(bt),
            None => {
                eprintln!("Unknown stage '{s}'; the vocabulary is: {}", syscribe_model::binding_time::active().names_hint());
                std::process::exit(2);
            }
        },
    };
    let windows = syscribe_model::staging::feature_windows(elements);
    let at_stage = |names: Vec<String>| -> Vec<String> {
        match stage_bt {
            None => names,
            Some(st) => names.into_iter().filter(|n| windows.get(n).map_or(true, |w| w.contains(st))).collect(),
        }
    };
    let outcome = if open { configure_open(elements, conf) } else { configure(elements, conf) };
    match outcome {
        ConfigureOutcome::Dormant => {
            if json {
                println!("[]");
            } else {
                println!("No feature model present — nothing to configure.");
            }
        }
        ConfigureOutcome::NotFound => {
            eprintln!("Configuration not found: {conf}");
            std::process::exit(1);
        }
        ConfigureOutcome::Report { satisfiable, forced_true, forced_false, free, explanation } => {
            let (forced_true, forced_false, free) = (at_stage(forced_true), at_stage(forced_false), at_stage(free));
            // ADR-SYS-FEATLIFE-001 decision 6: the retired features (deselected in every product, so
            // never a free choice) and the deprecated ones with their replacement. Additive keys,
            // present only when a feature carries such a status.
            let lifecycle = syscribe_model::feature_lifecycle::configure_marks(elements);
            if json {
                let mut doc = serde_json::json!({
                    "schemaVersion": "1.0",
                    "satisfiable": satisfiable,
                    "forcedTrue": forced_true,
                    "forcedFalse": forced_false,
                    "free": free,
                    "stage": stage_bt.map(|s| s.name()),
                    "reading": if open { "open" } else { "closed" },
                    "explanation": explanation,
                    "provenance": provenance_for(elements, conf).map(|p| syscribe_model::provenance::to_json(&p)),
                });
                if !lifecycle.retired.is_empty() {
                    doc["retired"] = serde_json::json!(lifecycle.retired);
                }
                if !lifecycle.deprecated.is_empty() {
                    doc["deprecated"] = serde_json::json!(lifecycle
                        .deprecated
                        .iter()
                        .map(|(f, r)| serde_json::json!({ "feature": f, "replacement": r }))
                        .collect::<Vec<_>>());
                }
                println!("{}", serde_json::to_string_pretty(&doc).unwrap());
            } else {
                println!("# Configure: {}", conf);
                println!();
                if let Some(st) = stage_bt {
                    println!("- stage: {} (only features whose binding window contains it are listed)", st.name());
                }
                if open {
                    println!("- reading: open (every feature the Configuration does not name is open)");
                }
                println!("- satisfiable: {}", satisfiable);
                if let Some(e) = &explanation {
                    println!("- conflict: {}", e);
                }
                if satisfiable {
                    let or_none = |v: &[String]| if v.is_empty() { "none".to_string() } else { v.join(", ") };
                    println!("- forced (true): {}", or_none(&forced_true));
                    println!("- forced (false): {}", or_none(&forced_false));
                    println!("- free: {}", or_none(&free));
                }
                if !lifecycle.retired.is_empty() {
                    println!("- retired (deselected in every product): {}", lifecycle.retired.join(", "));
                }
                for (f, r) in &lifecycle.deprecated {
                    let with = if r.is_empty() { String::new() } else { format!(" — use {}", r.join(", ")) };
                    println!("- deprecated: {f}{with}");
                }
                if let Some(p) = provenance_for(elements, conf) {
                    if !p.selections.is_empty() {
                        println!();
                        println!("## Feature selections");
                        println!();
                        println!("| Feature | Selected | Source | Stage |");
                        println!("|---|---|---|---|");
                        for s in &p.selections {
                            println!("| {} | {} | {} | {} |", s.feature, s.selected, s.source.describe(), s.stage.as_deref().unwrap_or("—"));
                        }
                    }
                    print_config_provenance(&p, None);
                }
            }
            if !satisfiable {
                std::process::exit(1);
            }
        }
    }
}

type VFinding = syscribe_model::validator::Finding;

/// The validate gate evaluated over one finding set (issue #3 / #18 / #126).
///
/// Shared by whole-model `validate`, `validate --config` and — once per variant —
/// `validate --all-configs`, so every mode applies `--deny`, `--max-warnings`,
/// `--warnings-as-errors` and `--profile` identically.
struct GateEval<'a> {
    errors: Vec<&'a VFinding>,
    warnings: Vec<&'a VFinding>,
    infos: Vec<&'a VFinding>,
    /// Every finding that trips the gate (flags ∪ profile).
    denied: Vec<&'a VFinding>,
    denied_by_flags: Vec<&'a VFinding>,
    denied_by_profile: Vec<&'a VFinding>,
    over_max: bool,
    /// `0` clean · `1` Error-severity findings · `2` warnings tripped a gate.
    exit_code: i32,
}

impl GateEval<'_> {
    fn gate_tripped(&self) -> bool {
        !self.denied.is_empty() || self.over_max
    }
}

/// Evaluate the gate over `findings`. A selected `--profile` contributes its
/// promoted findings additively with `--deny`/etc.; the flag-only and profile
/// denials are kept apart so the summary can attribute a trip to its cause.
/// `elements` resolves a finding's file to the element a scoped profile tests.
fn evaluate_gate<'a>(
    findings: &[&'a VFinding],
    gate: &GateOptions,
    profile: Option<&syscribe_model::config::Profile>,
    elements: &[RawElement],
) -> GateEval<'a> {
    use syscribe_model::validator::Severity;
    let errors: Vec<_> = findings.iter().filter(|f| f.severity == Severity::Error).copied().collect();
    let warnings: Vec<_> = findings.iter().filter(|f| f.severity == Severity::Warning).copied().collect();
    let infos: Vec<_> = findings.iter().filter(|f| f.severity == Severity::Info).copied().collect();

    let denied_by_flags = gate.denied(&warnings, &infos);
    let mut denied = denied_by_flags.clone();
    let mut denied_by_profile: Vec<&VFinding> = Vec::new();
    if let Some(p) = profile {
        let mut candidates = warnings.clone();
        candidates.extend(infos.iter().copied());
        for f in profile_promoted(p, elements, &candidates) {
            if !denied.iter().any(|d| std::ptr::eq(*d, f)) {
                denied.push(f);
                denied_by_profile.push(f);
            }
        }
    }
    let over_max = gate.max_warnings.is_some_and(|m| warnings.len() > m);
    // Exit code: errors dominate (1), then gated warnings (2), else clean (0).
    let exit_code = if !errors.is_empty() {
        1
    } else if !denied.is_empty() || over_max {
        2
    } else {
        0
    };
    GateEval { errors, warnings, infos, denied, denied_by_flags, denied_by_profile, over_max, exit_code }
}

/// The one-line `N errors, M warnings (…) — FAIL` verdict that opens every text report.
fn gate_summary_line(eval: &GateEval<'_>, gate: &GateOptions) -> String {
    let mut summary = format!("{} errors, {} warnings", eval.errors.len(), eval.warnings.len());
    let mut clauses: Vec<String> = Vec::new();
    if !eval.denied_by_flags.is_empty() {
        if gate.warnings_as_errors {
            clauses.push("all warnings promoted to errors (--warnings-as-errors)".to_string());
        } else {
            clauses.push(format!(
                "{} gated by --deny {}",
                eval.denied_by_flags.len(),
                sorted_codes(&eval.denied_by_flags).join(", ")
            ));
        }
    }
    if !eval.denied_by_profile.is_empty() {
        clauses.push(format!("{} gated by --profile", eval.denied_by_profile.len()));
    }
    if eval.over_max {
        clauses.push(format!("exceeds --max-warnings {}", gate.max_warnings.unwrap_or(0)));
    }
    if !clauses.is_empty() {
        summary.push_str(&format!(" ({})", clauses.join("; ")));
    }
    if !eval.errors.is_empty() || eval.gate_tripped() {
        summary.push_str(" — FAIL");
    }
    summary
}

/// Print a gated finding report (text or `--json`) and return its exit code
/// WITHOUT exiting. `clean_msg` is the line printed when there are no findings.
fn print_gated_report(
    findings: &[&VFinding],
    eval: &GateEval<'_>,
    gate: &GateOptions,
    json: bool,
    clean_msg: &str,
    baseline: Option<&BaselineView<'_>>,
) -> i32 {
    use syscribe_model::validator::Severity;
    let exit_code = eval.exit_code;

    if gate.summary {
        use std::collections::BTreeMap;
        let mut counts: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for f in findings {
            let sev = match f.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            };
            *counts.entry((f.code, sev)).or_insert(0) += 1;
        }
        if json {
            let items: Vec<serde_json::Value> = counts
                .iter()
                .map(|((c, s), n)| serde_json::json!({ "code": c, "severity": s, "count": n }))
                .collect();
            println!("{}", serde_json::to_string_pretty(&items).unwrap());
        } else if counts.is_empty() {
            println!("{clean_msg}");
        } else {
            println!("{}", gate_summary_line(eval, gate));
            println!();
            println!("| Code | Severity | Count |");
            println!("|---|---|---|");
            for ((c, s), n) in &counts {
                println!("| {c} | {s} | {n} |");
            }
        }
        if exit_code == 2 {
            for line in gate_report_lines(&eval.denied, eval.over_max, eval.warnings.len(), gate) {
                // Same streams as the full report: stderr alongside JSON, stdout in text.
                if json {
                    eprintln!("{}", line);
                } else {
                    println!("{}", line);
                }
            }
        }
        return exit_code;
    }

    if json {
        let item = |f: &VFinding, new: Option<bool>| {
            let mut v = serde_json::json!({
                "code": f.code,
                "severity": match f.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                    Severity::Info => "info",
                },
                "file": f.file,
                "message": f.message,
            });
            if let Some(n) = new {
                v["new"] = serde_json::json!(n);
            }
            v
        };
        // With a baseline every finding is listed, flagged `new`; only the new ones were gated.
        let items: Vec<serde_json::Value> = match baseline {
            Some(b) => b.flagged.iter().map(|(f, n)| item(f, Some(*n))).collect(),
            None => findings.iter().map(|f| item(f, None)).collect(),
        };
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
        if exit_code == 2 {
            for line in gate_report_lines(&eval.denied, eval.over_max, eval.warnings.len(), gate) {
                eprintln!("{}", line);
            }
        }
        return exit_code;
    }

    let note = |b: &BaselineView<'_>| {
        if b.preexisting > 0 {
            println!("{} pre-existing finding(s) accepted by {} — not shown, not gated.", b.preexisting, b.label);
        }
    };
    if findings.is_empty() {
        println!("{clean_msg}");
        if let Some(b) = baseline {
            note(b);
        }
        return exit_code;
    }

    // Leading pass/fail summary line (issue #116): always present in text mode.
    println!("{}", gate_summary_line(eval, gate));
    println!();

    let table = |label: &str, fs: &[&VFinding]| {
        if fs.is_empty() {
            return;
        }
        println!("{} ({}):", label, fs.len());
        println!();
        println!("| Code | File | Message |");
        println!("|---|---|---|");
        for f in fs {
            println!("| {} | {} | {} |", f.code, f.file, f.message);
        }
        println!();
    };
    table("Errors", &eval.errors);
    table("Warnings", &eval.warnings);
    table("Informational", &eval.infos);
    if let Some(b) = baseline {
        note(b);
        println!();
    }

    if exit_code == 2 {
        for line in gate_report_lines(&eval.denied, eval.over_max, eval.warnings.len(), gate) {
            println!("{}", line);
        }
    }
    exit_code
}

/// What `--new-since` / `--baseline-file` decided about each finding (GH #431).
struct BaselineView<'a> {
    /// Every (file-filtered) finding in original order, with whether it is new.
    flagged: Vec<(&'a VFinding, bool)>,
    preexisting: usize,
    label: String,
}

/// Apply the baseline options of `gate` to `all`: returns the findings to gate/print (the new
/// ones, after `--file`) and the view for the report. With no baseline option the findings are just
/// the `--file`-filtered ones. `--write-baseline` saves the full current list first. Any failure is a
/// usage error: exit 1.
fn apply_baseline<'a>(
    all: &'a [VFinding],
    gate: &GateOptions,
    elements: &[RawElement],
    config: &syscribe_model::config::ValidateConfig,
    file_filter: Option<&str>,
    validate_old: &dyn Fn(&[RawElement], &syscribe_model::config::ValidateConfig) -> Vec<VFinding>,
) -> (Vec<&'a VFinding>, Option<BaselineView<'a>>) {
    use syscribe_model::finding_baseline as fb;
    let die = |m: String| -> ! {
        eprintln!("Error: {m}");
        std::process::exit(1)
    };
    if gate.new_since.is_some() && gate.baseline_file.is_some() {
        die("--new-since and --baseline-file are mutually exclusive".into());
    }
    if let Some(path) = &gate.write_baseline {
        let refs: Vec<&VFinding> = all.iter().collect();
        let text = fb::to_json(&fb::entries_for(&refs, elements));
        if let Err(e) = syscribe_model::fsio::write(path, text) {
            die(format!("cannot write {}: {e}", path.display()));
        }
        eprintln!("{} {} finding(s) to {}", syscribe_model::fsio::wrote(), all.len(), path.display());
    }
    let source = match (&gate.new_since, &gate.baseline_file) {
        (Some(rev), _) => Some((fb::Source::Rev(rev.clone()), format!("`{rev}`"))),
        (_, Some(p)) => Some((fb::Source::File(p.clone()), format!("`{}`", p.display()))),
        _ => None,
    };
    let Some((source, label)) = source else {
        return (filter_by_file(all, file_filter), None);
    };
    let marks = fb::mark_new(&source, all, elements, config, validate_old).unwrap_or_else(|m| die(m));
    let in_scope = |f: &VFinding| file_filter.is_none_or(|ff| f.file.contains(ff));
    let flagged: Vec<(&VFinding, bool)> =
        all.iter().zip(marks).filter(|(f, _)| in_scope(f)).collect();
    let gated: Vec<&VFinding> = flagged.iter().filter(|(_, n)| *n).map(|(f, _)| *f).collect();
    let preexisting = flagged.len() - gated.len();
    (gated, Some(BaselineView { flagged, preexisting, label }))
}

/// Findings whose file matches the optional `--file` filter.
fn filter_by_file<'a>(findings: &'a [VFinding], file_filter: Option<&str>) -> Vec<&'a VFinding> {
    findings
        .iter()
        .filter(|f| file_filter.is_none_or(|ff| f.file.contains(ff)))
        .collect()
}

/// Exit-code contract for `validate` (issue #3):
/// `0` clean · `1` Error-severity findings · `2` warnings tripped a gate.
/// (Usage errors — an undefined `--profile`, an unresolvable `--config`, a
/// malformed flag value — exit `1` before this runs; `2` is only ever a gate.)
pub fn cmd_validate(
    elements: &[RawElement],
    config: &syscribe_model::config::ValidateConfig,
    gate: &GateOptions,
    profile: Option<&syscribe_model::config::Profile>,
    file_filter: Option<&str>,
    json: bool,
) {
    let result = syscribe_model::validator::validate_with_config(elements, config);
    // The agent policy's audit (GH #442): malformed `[agents]` entries, and agent commits that changed a
    // protected path or set a human-only status. Plain validation only — it reads git history.
    let mut all = result.findings;
    if let Some(root) = &config.model_root {
        all.extend(crate::policy_gate::audit_findings(root, elements));
    }
    let (findings, view) = apply_baseline(&all, gate, elements, config, file_filter, &|e, c| {
        syscribe_model::validator::validate_with_config(e, c).findings
    });
    let eval = evaluate_gate(&findings, gate, profile, elements);
    let code = print_gated_report(&findings, &eval, gate, json, "0 errors, 0 warnings — model is valid.", view.as_ref());
    if code != 0 {
        std::process::exit(code);
    }
}

/// Stable display id for an element: `id:` when present, else qualified name.
fn cfg_id(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// `validate --config <C>`: full re-validation in the configuration lens, under
/// the same gate, `--profile` and `--file` handling as whole-model `validate`
/// (issue #126).
pub fn cmd_validate_projected(
    elements: &[RawElement],
    config: &syscribe_model::config::ValidateConfig,
    gate: &GateOptions,
    profile: Option<&syscribe_model::config::Profile>,
    file_filter: Option<&str>,
    json: bool,
    sel: &syscribe_model::projection::Selection,
) {
    let all = syscribe_model::projection::validate_projected(elements, config, sel);
    // The same variant (feature selection) is judged at the earlier revision.
    let (findings, view) = apply_baseline(&all, gate, elements, config, file_filter, &|e, c| {
        syscribe_model::projection::validate_projected(e, c, sel)
    });
    let eval = evaluate_gate(&findings, gate, profile, elements);
    let code = print_gated_report(&findings, &eval, gate, json, "0 errors, 0 warnings — variant is valid.", view.as_ref());
    if code != 0 {
        std::process::exit(code);
    }
}

/// Worst of two `validate` exit codes under the precedence `1` > `2` > `0`
/// (errors dominate a tripped gate, which dominates clean).
fn worst_exit(a: i32, b: i32) -> i32 {
    let rank = |c: i32| match c {
        1 => 2,
        2 => 1,
        _ => 0,
    };
    if rank(b) > rank(a) { b } else { a }
}

/// One stored Configuration's row of `validate --all-configs`.
pub struct AllConfigsRow {
    pub id: String,
    pub errors: usize,
    pub warnings: usize,
    pub gated: usize,
    /// The variant's `validate` exit code: `1` errors, `2` a tripped gate, `0` clean.
    pub code: i32,
}

/// The `result` word of an exit code: `error`, `gate` or `pass`.
pub fn all_configs_result_word(code: i32) -> &'static str {
    match code {
        1 => "error",
        2 => "gate",
        _ => "pass",
    }
}

impl AllConfigsRow {
    /// The row as `validate --all-configs --json` prints it.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "configuration": self.id,
            "errors": self.errors,
            "warnings": self.warnings,
            "gated": self.gated,
            "result": all_configs_result_word(self.code),
        })
    }
}

/// The lens validation of every stored Configuration, the gate (flags + `--profile`, and `--file`)
/// evaluated **per variant**: the rows sorted by id, and the worst per-variant exit code. Shared by
/// `validate --all-configs` and the language server's `syscribe.validateAllConfigurations` (GH #383).
pub fn validate_all_configs_rows(
    elements: &[RawElement],
    config: &syscribe_model::config::ValidateConfig,
    gate: &GateOptions,
    profile: Option<&syscribe_model::config::Profile>,
    file_filter: Option<&str>,
) -> (Vec<AllConfigsRow>, i32) {
    let mut configs: Vec<&RawElement> = elements
        .iter()
        .filter(|e| e.frontmatter.element_type.as_ref() == Some(&ElementType::Configuration))
        .collect();
    configs.sort_by_key(|a| cfg_id(a));

    let mut worst = 0;
    let mut rows: Vec<AllConfigsRow> = Vec::new();
    for cfg in &configs {
        let sel = cfg.frontmatter.feature_selections();
        // Each variant is judged on its own evidence (GH #258, REQ-TRS-CFGRES-001).
        let own;
        let config = if config.results.as_ref().is_some_and(|r| syscribe_model::evidence_transfer::needs_config_views(r, &config.transfer)) {
            let mut c = config.clone();
            // ADR-SYS-EVXFER-001: with `[results] transfer` on, also the evidence other Configurations transfer.
            c.results = c.results.as_ref().map(|r| syscribe_model::evidence_transfer::Transfer::new(elements, &config.transfer).effective_for_config(r, &cfg_id(cfg)));
            own = c;
            &own
        } else {
            config
        };
        syscribe_model::projection::set_current_config(Some(cfg.qualified_name.clone()));
        let all = syscribe_model::projection::validate_projected(elements, config, &sel);
        let findings = filter_by_file(&all, file_filter);
        let eval = evaluate_gate(&findings, gate, profile, elements);
        worst = worst_exit(worst, eval.exit_code);
        rows.push(AllConfigsRow {
            id: cfg_id(cfg),
            errors: eval.errors.len(),
            warnings: eval.warnings.len(),
            gated: eval.denied.len(),
            code: eval.exit_code,
        });
    }
    (rows, worst)
}

/// The closing line of `validate --all-configs`: `N configuration(s): a pass, b gate, c error`.
pub fn all_configs_summary_line(rows: &[AllConfigsRow], worst: i32) -> String {
    let n = |code: i32| rows.iter().filter(|r| r.code == code).count();
    format!(
        "{} configuration(s): {} pass, {} gate, {} error{}",
        rows.len(),
        n(0),
        n(2),
        n(1),
        if worst != 0 { " — FAIL" } else { "" }
    )
}

/// `validate --all-configs`: run the lens validation for every stored
/// Configuration, evaluate the gate (flags + `--profile`, and `--file`) **per
/// variant**, summarise, and exit with the worst per-variant code
/// (`1` any variant has errors · else `2` any variant tripped a gate · else `0`).
pub fn cmd_validate_all_configs(
    elements: &[RawElement],
    config: &syscribe_model::config::ValidateConfig,
    gate: &GateOptions,
    profile: Option<&syscribe_model::config::Profile>,
    file_filter: Option<&str>,
    json: bool,
) {
    if gate.new_since.is_some() || gate.baseline_file.is_some() || gate.write_baseline.is_some() {
        eprintln!("Error: --new-since, --baseline-file and --write-baseline do not combine with --all-configs; use --config <C> for one variant");
        std::process::exit(1);
    }
    let (rows, worst) = validate_all_configs_rows(elements, config, gate, profile, file_filter);
    let result_word = all_configs_result_word;

    if json {
        let items: Vec<serde_json::Value> = rows.iter().map(AllConfigsRow::to_json).collect();
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
    } else if rows.is_empty() {
        println!("No configurations to validate.");
    } else {
        println!("# Validate all configurations");
        println!();
        println!("| Configuration | Errors | Warnings | Result |");
        println!("|---|---|---|---|");
        for r in &rows {
            println!("| {} | {} | {} | {} |", r.id, r.errors, r.warnings, result_word(r.code));
        }
        let n = |code: i32| rows.iter().filter(|r| r.code == code).count();
        println!();
        println!("{}", all_configs_summary_line(&rows, worst));
        if n(2) > 0 {
            println!(
                "Gate failure: {} variant(s) tripped a gate; run `validate --config <id>` with the same flags for the per-finding detail.",
                n(2)
            );
        }
    }
    if worst != 0 {
        std::process::exit(worst);
    }
}

/// `diff --config A --config B`: elements active in one variant but not the other, and the parameters whose
/// effective value differs (every parameter with `all`, GH #466).
pub fn cmd_diff(elements: &[RawElement], a: &str, b: &str, json: bool, all: bool) {
    use std::collections::BTreeSet;
    use syscribe_model::projection::{project, resolve_config_flag, SelectionOutcome};

    let sel_of = |arg: &str| -> syscribe_model::projection::Selection {
        match resolve_config_flag(elements, arg) {
            SelectionOutcome::Resolved(s) => s,
            SelectionOutcome::Dormant => {
                eprintln!("No feature model present — nothing to diff.");
                std::process::exit(0);
            }
            SelectionOutcome::Error(m) => {
                eprintln!("{m}");
                std::process::exit(1);
            }
        }
    };
    let id_or_qn =
        |e: &RawElement| e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
    let (view_a, view_b) = (project(elements, &sel_of(a)), project(elements, &sel_of(b)));
    let sa: BTreeSet<String> = view_a.iter().map(&id_or_qn).collect();
    let sb: BTreeSet<String> = view_b.iter().map(&id_or_qn).collect();
    let only_a: Vec<&String> = sa.difference(&sb).collect();
    let only_b: Vec<&String> = sb.difference(&sa).collect();

    // Elements in both products whose stereotype applications differ (REQ-TRS-META-025): an application
    // with its own `appliesWhen:` is in one product and not the other.
    let apps_of = |e: &RawElement| -> Vec<String> {
        let mut v: Vec<String> = syscribe_model::element::metadata_applications(&e.frontmatter.metadata).into_iter().map(|m| m.def).collect();
        v.sort();
        v
    };
    let mut meta_diff: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    for ea in &view_a {
        let Some(eb) = view_b.iter().find(|x| x.qualified_name == ea.qualified_name) else { continue };
        let (da, db) = (apps_of(ea), apps_of(eb));
        if da == db {
            continue;
        }
        let minus = |x: &Vec<String>, y: &Vec<String>| -> Vec<String> {
            let mut rest = y.clone();
            x.iter().filter(|d| !rest.iter().position(|r| r == *d).map(|i| rest.remove(i)).is_some()).cloned().collect()
        };
        meta_diff.push((ea.qualified_name.clone(), minus(&da, &db), minus(&db, &da)));
    }

    // Inline usages and connections gated by their own `appliesWhen:` (GH #448): same element in both products,
    // different entries.
    let entries_of = |e: &RawElement| -> Vec<String> {
        let fm = &e.frontmatter;
        let key = |x: &serde_yaml::Value, list: &str| -> Option<String> {
            let m = x.as_mapping()?;
            let g = |k: &str| m.get(k).and_then(|v| v.as_str());
            Some(match (g("name"), g("from"), g("to")) {
                (Some(n), _, _) => format!("{list}:{n}"),
                (None, Some(f), Some(t)) => format!("{list}:{f} -> {t}"),
                _ => return None,
            })
        };
        let mut v: Vec<String> = Vec::new();
        for (list, xs) in [("features", &fm.features), ("connections", &fm.connections), ("flowConnections", &fm.flow_connections)] {
            v.extend(xs.iter().flatten().filter_map(|x| key(x, list)));
        }
        // A sub-state or a transition of a state machine (GH #649, REQ-TRS-SMVAR-003).
        for en in syscribe_model::variant_values::entries(fm) {
            match en.list {
                "subStates" => v.push(format!("subStates:{}", en.path)),
                "transitions" => v.push(syscribe_model::variant_values::describe(&en).replace('`', "")),
                _ => {}
            }
        }
        v.sort();
        v
    };
    // A `features:` entry present in both whose value, unit, type or typedBy differs (GH #601, REQ-TRS-VARVAL-005
    // #diff): two alternatives of a gated group, or a value bound to a parameter the products bind differently.
    // Keyed by its path (`features:outer.inner`); the first entry of a path in each product.
    let values_of = |e: &RawElement| -> Vec<(String, serde_json::Value, String)> {
        let mut out: Vec<(String, serde_json::Value, String)> = Vec::new();
        for en in syscribe_model::variant_values::entries(&e.frontmatter) {
            if en.list != "features" || en.name.is_none() {
                continue;
            }
            let key = format!("features:{}", en.path);
            if out.iter().any(|(k, _, _)| *k == key) {
                continue;
            }
            let m = en.map;
            let mut side = serde_json::Map::new();
            for (field, v) in [("value", m.get("value").or_else(|| m.get("default"))), ("unit", m.get("unit")), ("type", m.get("type")), ("typedBy", m.get("typedBy"))] {
                if let Some(v) = v.filter(|v| !v.is_null()) {
                    side.insert(field.into(), serde_json::to_value(v).unwrap_or(serde_json::Value::Null));
                }
            }
            let mut text = syscribe_model::variant_values::entry_value_text(m).unwrap_or_else(|| "(no value)".into());
            if let Some(t) = m.get("typedBy").or_else(|| m.get("type")).and_then(|v| v.as_str()) {
                text.push_str(&format!(" : {t}"));
            }
            out.push((key, serde_json::Value::Object(side), text));
        }
        out
    };
    let mut usage_diff: Vec<(String, Vec<String>, Vec<String>, Vec<(String, serde_json::Value, serde_json::Value, String)>)> = Vec::new();
    for ea in &view_a {
        let Some(eb) = view_b.iter().find(|x| x.qualified_name == ea.qualified_name) else { continue };
        let (da, db) = (entries_of(ea), entries_of(eb));
        let (oa, ob): (Vec<String>, Vec<String>) = (da.iter().filter(|x| !db.contains(x)).cloned().collect(), db.iter().filter(|x| !da.contains(x)).cloned().collect());
        let vb = values_of(eb);
        let changed: Vec<(String, serde_json::Value, serde_json::Value, String)> = values_of(ea)
            .into_iter()
            .filter_map(|(k, a, ta)| {
                let (_, b, tb) = vb.iter().find(|(kb, _, _)| *kb == k)?;
                (a != *b).then(|| (k, a, b.clone(), format!("{ta} -> {tb}")))
            })
            .collect();
        if !oa.is_empty() || !ob.is_empty() || !changed.is_empty() {
            usage_diff.push((ea.qualified_name.clone(), oa, ob, changed));
        }
    }

    let param_rows = crate::paramdiff::rows(elements, a, b, all).unwrap_or_default();

    if json {
        // Where each differing element lives (GH #423), so a front end can jump to it.
        let change = |side: &str, ids: &[&String], view: &[RawElement]| -> Vec<serde_json::Value> {
            ids.iter()
                .filter_map(|id| view.iter().find(|e| &id_or_qn(e) == *id))
                .map(|e| serde_json::json!({
                    "element": id_or_qn(e),
                    "qualifiedName": e.qualified_name,
                    "type": type_label(e.frontmatter.element_type.as_ref().unwrap_or(&ElementType::Unknown)),
                    "side": side,
                    "location": crate::changeimpact::location(e),
                }))
                .collect()
        };
        let mut changes = change("onlyInA", &only_a, &view_a);
        changes.extend(change("onlyInB", &only_b, &view_b));
        let mut out = serde_json::json!({
            "schemaVersion": "1.0",
            "onlyInA": only_a,
            "onlyInB": only_b,
            "changes": changes,
        });
        out["parameters"] = serde_json::json!(param_rows);
        if !usage_diff.is_empty() {
            out["usages"] = serde_json::json!(usage_diff
                .iter()
                .map(|(e, a, b, ch)| {
                    let mut u = serde_json::json!({"element": e, "onlyInA": a, "onlyInB": b});
                    if !ch.is_empty() {
                        u["changed"] = serde_json::json!(ch.iter().map(|(k, va, vb, _)| serde_json::json!({"entry": k, "a": va, "b": vb})).collect::<Vec<_>>());
                    }
                    u
                })
                .collect::<Vec<_>>());
        }
        if !meta_diff.is_empty() {
            out["metadata"] = serde_json::json!(meta_diff
                .iter()
                .map(|(e, a, b)| serde_json::json!({"element": e, "onlyInA": a, "onlyInB": b}))
                .collect::<Vec<_>>());
        }
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
    } else {
        println!("# Variant diff: {} vs {}", a, b);
        println!();
        println!("Only in {} ({}):", a, only_a.len());
        for x in &only_a {
            println!("  + {}", x);
        }
        println!();
        println!("Only in {} ({}):", b, only_b.len());
        for x in &only_b {
            println!("  - {}", x);
        }
        if !param_rows.is_empty() {
            crate::paramdiff::print_text(&param_rows, a, b, all);
        }
        if !usage_diff.is_empty() {
            println!();
            println!("Inline usages and connections that differ ({}):", usage_diff.len());
            for (e, da, db, ch) in &usage_diff {
                if !da.is_empty() || !db.is_empty() {
                    println!("  ~ {e}: only in {a}: [{}]; only in {b}: [{}]", da.join(", "), db.join(", "));
                }
                for (k, _, _, text) in ch {
                    println!("  ~ {e} {k}: {text}");
                }
            }
        }
        if !meta_diff.is_empty() {
            println!();
            println!("Stereotype applications that differ ({}):", meta_diff.len());
            for (e, da, db) in &meta_diff {
                println!("  ~ {e}: only in {a}: [{}]; only in {b}: [{}]", da.join(", "), db.join(", "));
            }
        }
    }
}

/// Build human-readable lines explaining why the warning gate tripped.
fn gate_report_lines(
    denied: &[&syscribe_model::validator::Finding],
    over_max: bool,
    warn_total: usize,
    gate: &GateOptions,
) -> Vec<String> {
    let mut lines = Vec::new();
    if !denied.is_empty() {
        let label = if gate.warnings_as_errors {
            "all warnings promoted to errors (--warnings-as-errors)".to_string()
        } else {
            format!("denied warning codes ({})", sorted_codes(denied).join(", "))
        };
        lines.push(format!("Gate failure (exit 2): {} — {} finding(s).", label, denied.len()));
    }
    if over_max {
        lines.push(format!(
            "Gate failure (exit 2): warning count {} exceeds --max-warnings {}.",
            warn_total,
            gate.max_warnings.unwrap()
        ));
    }
    lines
}

fn sorted_codes(findings: &[&syscribe_model::validator::Finding]) -> Vec<String> {
    let mut codes: Vec<String> = findings.iter().map(|f| f.code.to_string()).collect();
    codes.sort();
    codes.dedup();
    codes
}

pub fn cmd_path_for(elements: &[RawElement], resolver: &Resolver, key: &str) {
    match resolve(elements, resolver, key) {
        Some(e) => println!("{}", e.file_path),
        None => {
            eprintln!("Element not found: {key}");
            std::process::exit(1);
        }
    }
}

pub fn cmd_check_ref(elements: &[RawElement], resolver: &Resolver, config: &syscribe_model::config::ValidateConfig, key: &str) {
    // Item / question reference (GH #453): `REQ-X#slug`, `REQ-X#5`, `REQ-X item 5`, `PI-Y#Q3`.
    if resolver.resolve_ref(elements, key).is_none() {
        if let Some((elem_part, part)) = syscribe_model::req_items::parse_ref(key) {
            use syscribe_model::req_items::{self as ri, Target};
            let Some(t) = ri::resolve_elem(elements, resolver, &elem_part) else {
                println!("unresolved: '{elem_part}' does not match any element qname or stable ID");
                std::process::exit(1);
            };
            if !ri::applies(t, &part) {
                println!("unresolved: '{key}' — {} is a {}; item references (`#slug`, `#5`, `item 5`) need a Requirement, question (`#Qn`) and acceptance-criterion (`#An`) references a PlanningItem", elem_part, tl(t.frontmatter.element_type.as_ref()));
                std::process::exit(1);
            }
            match ri::lookup(t, &part) {
                Ok(Target::Item(it)) => {
                    println!("resolved  {}{}", t.qualified_name, part.suffix());
                    println!("type      Requirement item");
                    println!("item      {}{}", it.number, it.anchor.as_deref().map(|a| format!(" {{#{a}}}")).unwrap_or_default());
                    println!("text      {}", it.text.lines().next().unwrap_or("").trim());
                    println!("file      {}", t.file_path);
                }
                Ok(Target::Question(q)) => {
                    println!("resolved  {}", q.reference());
                    println!("type      PlanningItem question");
                    println!("status    {}", q.status);
                    println!("text      {}", q.text);
                    if let Some(a) = &q.answer {
                        println!("answer    {a}");
                    }
                    println!("file      {}", t.file_path);
                }
                Ok(Target::Criterion(c)) => {
                    // GH #624 (REQ-TRS-PLANITEM-019 #cite): the criterion's text and whether it is met.
                    let ev = syscribe_model::acceptance::evaluate_with_config(t, elements, resolver, config);
                    let x = ev.iter().find(|x| x.criterion.id == c.id);
                    println!("resolved  {}", c.reference());
                    println!("type      PlanningItem acceptance criterion");
                    println!("text      {}", c.text);
                    if let Some(x) = x {
                        let state = match x.state {
                            syscribe_model::acceptance::State::Met => "met".to_string(),
                            syscribe_model::acceptance::State::Waived => format!("waived: {}", x.waivers().join("; ")),
                            syscribe_model::acceptance::State::Unmet => format!("unmet ({})", x.why_unmet()),
                        };
                        println!("state     {state}");
                        if !x.entries.is_empty() {
                            println!("evidence  {}", x.entries.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join(", "));
                        }
                    }
                    println!("file      {}", t.file_path);
                }
                Err(why) => {
                    println!("unresolved: '{key}' — {why}");
                    std::process::exit(1);
                }
            }
            return;
        }
    }
    match resolver.resolve_ref(elements, key) {
        Some(e) => {
            let type_str = tl(e.frontmatter.element_type.as_ref());
            println!("resolved  {}", e.qualified_name);
            println!("type      {}", type_str);
            println!("file      {}", e.file_path);
        }
        None => {
            println!("unresolved: '{}' does not match any element qname or stable ID", key);
            std::process::exit(1);
        }
    }
}

/// Next free stable id for `prefix`, e.g. `next_id_value(.., "REQ-FX")` → `REQ-FX-004`
/// when `REQ-FX-001`/`REQ-FX-003` exist. Reused by the CLI `next-id` command and the
/// MCP `next_id` tool so both compute identically. An id named by an overlay's `overlays:` — even a dangling
/// overlay whose requirement was pruned from the source — counts as taken (ADR-SYS-OVERLAY-001 point 4), so a
/// new requirement never inherits an orphaned overlay.
pub fn next_id_value(elements: &[RawElement], prefix: &str) -> String {
    let prefix_with_dash = format!("{}-", prefix.trim_end_matches('-'));
    let max_n = taken_ids(elements).iter().filter_map(|id| id.strip_prefix(&prefix_with_dash)?.parse::<u32>().ok()).max().unwrap_or(0);
    format!("{}{:03}", prefix_with_dash, max_n + 1)
}

/// Every stable id in use: the elements' own and those named by overlays.
fn taken_ids(elements: &[RawElement]) -> Vec<String> {
    syscribe_model::reserved_ids::taken_ids(elements)
}

/// The skeleton frontmatter+body for a known element type, or `None` for an
/// unknown type (and for `FMEAEntry`, which is synthesised from a `FMEASheet`).
/// Reused by the CLI `template` command and the MCP `template` tool.
pub fn template_str(type_name: &str) -> Option<&'static str> {
    let out = match type_name.to_lowercase().as_str() {
        "requirement" => r#"---
type: Requirement
id: REQ-PREFIX-001
name: "The system shall ..."
status: draft
requirementKind: system
reqDomain: system
verificationMethod: test
# silLevel: 1
# asilLevel: A
# dalLevel: B
# derivedFrom:
#   - REQ-PARENT-001
# breakdownAdr: ADR-XXX-001
# decompositionKind: independent   # ASIL D / SIL 4 decomposition: independent | redundant | diverse
# derivedFromSafetyGoal: SG-PREFIX-001
# derivedFromCybersecurityGoal: CSG-PREFIX-001
# budgetChecks:   # a margin requirement verified by `syscribe budgets` (with verificationMethod: analysis)
#   - element: Hardware::Mcu    # a hardware PartDef/Part with a capacity
#     resource: ram             # ram | flash | nvm | cpu
#     maxUtilisation: 80        # optional percent; default: the part's margin (W694 when over, E694 when malformed)
# amendments:   # once approved, record every change instead of editing silently (W324 with [traceability] require_amendments)
#   - date: 2026-01-31          # ISO date of the change
#     by: alice                 # who made it
#     reason: "Also covers message B"
#     kind: clarification       # clarification | scope-change (a scope-change needs ref: to the owner's decision, W325)
#     ref: PI-PREFIX-001#Q1     # optional: answered question, ReviewRecord id or commit sha
# earsPattern: event   # optional: ubiquitous | event | state | unwanted | optional | complex (W118 when a sentence differs)
# lintWaivers:   # a requirement-lint finding judged acceptable (`syscribe help req-lint`)
#   - code: W110                # W110–W118
#     match: suitable           # optional: only this word or phrase
#     reason: "IEC 61851 defines a suitable connector"
#     by: alice
---

The system shall ...

<!-- Optional: state several obligations as a numbered list. `{#slug}` after the number
     anchors an item so other elements can cite it as REQ-PREFIX-001#first-obligation
     (preferred over REQ-PREFIX-001#1, which shifts when an item is inserted). Delete the
     list if unneeded. -->
1. {#first-obligation} **First obligation.** The system shall ...
2. {#second-obligation} **Second obligation.** The system shall ...

<!-- State a design value by reference, not by copy: `{{Elem.attr}}` (an id or qualified
     name, then an attribute, e.g. `{{Design::Limits.maxFrame}}`) renders the attribute's
     current value and unit in show and export-html; validate checks it (E331). A copied
     number goes stale when the design changes (W096). -->

## Rationale

Why this requirement exists.
"#,
        "testcase" => r#"---
type: TestCase
id: TC-PREFIX-001
name: "Verify that ..."
status: draft
testLevel: L5
# securityTestMethod: fuzz   # optional (ISO/SAE 21434 §13.3): fuzz | penetration_test |
#                            #   security_regression | vulnerability_scan | threat_modeling (W809 if other)
coverageTarget: statement
verifies:
  - REQ-PREFIX-001
# linkProvenance:   # how a link was asserted, keyed by its target (link-review record; needed for links an agent adds
#   REQ-PREFIX-001: {method: agent, by: agent-7, date: 2026-01-31}   # under [traceability] require_reviewed_links)
# Each testFunctions[].scenario MUST match a `Scenario:` title below 1:1 (E106).
# sourceFile + function enable function-level traceability (W009).
# testFunctions:
#   - function: "mymod::tests::normal_case"   # last segment resolved in sourceFile
#     scenario: "Normal case"                 # must equal a Scenario: title below
# sourceFile: tests/my_tests.rs
# runsOn: [TE-PREFIX-001]    # judged on these rigs: results are kept per TestEnvironment (`ingest-results --environment`)
# extRef: "RIG:SYS-012"    # the id your test tool uses; `ingest-results --format records` joins a result named by it
# transferable: false      # never transfer this test's results to another Configuration ([results] transfer; its
#                          # outcome depends on something the model does not capture, e.g. calibration data)
# recurs: {every: P1Y, grace: P1M}   # a periodic proof test: due again a year after its latest pass
#                          # (P6M, monthly, every 2 years; `syscribe help due`; validate --as-of raises W780 overdue)
---

## Test Procedure

```gherkin
Feature: ...

  Scenario: Normal case
    Given ...
    When ...
    Then ...
```

> Tip: run `syscribe scaffold-gherkin TC-PREFIX-001 --fix` to auto-insert any
> `Scenario:` blocks missing for the `testFunctions[].scenario` entries above.
>
> Write a design value in a scenario as `{{Elem.attr}}`, e.g.
> `Given a frame of {{Design::Limits.maxFrame}}`, not as a copied number: it renders as
> the current value and unit in show and export-html, and `refs Elem.attr` finds every use.
"#,
        "testplan" => r#"---
type: TestPlan
id: TP-PREFIX-001
name: "..."
status: draft
scope: integration   # unit|smoke|integration|hil|certification|security|regression
# configurations: [CONF-PREFIX-001]   # the product variant(s); omit = config-agnostic
# runsOn: [TE-PREFIX-001]              # judged on each of these rigs: all must pass (results are kept per rig)
# conditions:                          # optional required coverage: axes of named points
#   ambient: [{name: cold, value: -20 degC}, {name: hot, value: 70 degC}]
# minUnits: 2                          # distinct units that must pass at each point
# mode: each                           # each (default) | product; or list required `points:` instead
# demonstrates:                        # optional: goals/requirements this plan evidences
#   - SG-PREFIX-001
testCases:                             # explicit members (TC-*)
  - TC-PREFIX-001
# selection:                           # optional additive query, unioned with testCases
#   testLevels: [L3, L4]
#   domains: [software]
#   tags: [integration]
---

Objectives, entry/exit criteria, test environment and responsibilities.

Inspect with `syscribe -m model/ testplan TP-PREFIX-001`.
"#,
        "adr" => r#"---
type: ADR
id: ADR-PREFIX-001
name: "Decision title"
status: proposed
# supersedes: ADR-PREFIX-000   # the ADR(s) this replaces; mark them status: superseded
# amendments:   # once accepted, amend instead of editing silently: `syscribe set ADR-PREFIX-001 amendment.add kind=… reason=… --by <you>`
#   - date: 2026-01-31          # ISO date of the change
#     by: alice                 # who made it
#     reason: "Patch also applies to message B"
#     kind: scope-change        # clarification | scope-change (a scope-change needs ref: to the owner's decision, W325)
#     ref: PI-PREFIX-001#Q1     # answered question, ReviewRecord id or commit sha
---

## Context

What is the issue that motivates this decision?

## Decision

What was decided.

## Consequences

What are the results of this decision?
"#,
        "planningitem" => r#"---
type: PlanningItem
id: PI-PREFIX-001
name: "Short description of the work"
status: todo               # todo | in_progress | blocked | done
itemType: task              # bug | task | feature (optional)
# priority: urgent | high | medium | low   (optional, absent = medium, E729 otherwise; `next` offers
#                            # the most pressing first, and an item inherits the priority of the open work waiting on it)
# A top-level item (no parent:) MUST set achieves: (E713/E714/E715): a Requirement, or a
# SafetyGoal | CybersecurityGoal | ADR | Argument | TestPlan | Baseline.
achieves:
  - REQ-PREFIX-001
# A child item sets parent: instead of achieves: (single-parent tree, E712 cycle check).
# parent: PI-PREFIX-001
# blockedBy:                # what this item is waiting on; permissively resolved like evidence.ref
#   - PI-PREFIX-002
# assignedTo: jdoe           # single Unix-style username (E723; optionally checked against [users] in .syscribe.toml)
# acceptance:               # what this item must deliver, written before the work starts (GH #624);
#                            # add with `set PI-PREFIX-001 acceptance.add text=…` (allocates A1, A2, …).
#                            # A done item meets each through evidence naming it (E737). A product
#                            # obligation belongs in a Requirement, not here.
#   - id: A1
#     text: "Each service has an L1 TestCase"
# evidence:                 # required (non-waived, resolving) on a leaf item claiming status: done (E719)
#   - ref: TC-PREFIX-001
#     criterion: A1          # optional: the acceptance criteria this entry proves (A1, or [A1, A2]; E736)
#   - path: src/some_file.rs
#     rationale: "Why this entry is waived instead of resolving"
#   - commit: "3f9c2a1"      # the commit that delivered it: 7-40 hex, checked against git (E728);
#                            # quote an all-digit hash. [planning] in .syscribe.toml can require one
#                            # on a done leaf (W321) and check it touches the paths above (W320).
# questions:                # decisions awaiting an answer; add with `set PI-PREFIX-001 question.add text=…`
#   - id: Q1
#     text: "Which UART does the debug console use?"
#     recommended: UART2
#     status: open           # open | answered | deferred
#     answerBy: human        # human | any — human: only a person answers it (an agent's answer is refused, W323);
#                            # default any, or human under [agents] human_only_answers = true
# recurs: P1M               # a recurring chore: P1W | P3M | yearly | every 6 weeks | {every: P1M, on: "01",
#                            # grace: P7D, lead: P3D}. Never set a recurring item done for an occurrence
#                            # (status: done ends the recurrence): log it with `set PI-PREFIX-001 completion.add`.
# completions:              # the occurrence log (E781); `syscribe -m model/ due` shows the next due date
#   - date: 2026-01-01
#     outcome: done          # done | skipped | failed (only done counts)
#     by: jdoe
#     evidence:
#       - path: reports/2026-01.pdf
---

Describe the work item. Inspect with `syscribe -m model/ show PI-PREFIX-001`.
"#,
        "zone" => r#"---
type: Zone
id: ZN-PREFIX-001
name: "Control Zone"
status: approved          # draft | review | approved | deprecated
targetSL: 3               # required Security Level 1-4 (IEC 62443-3-3)
achievedSL: 3             # assessed SL (W950 if below targetSL; W973 if absent on an approved zone)
members:                  # PartDef/Part qnames or stable IDs in this zone
  - Logical::PLCController
# rationale: "SL 3 due to potential for significant process disruption."
---

What this security zone groups and why this Security Level.
"#,
        "conduit" => r#"---
type: Conduit
id: CD-PREFIX-001
name: "ControlToField"
status: approved          # draft | review | approved | deprecated
fromZone: ZN-PREFIX-001
toZone: ZN-PREFIX-002
achievedSL: 3             # SL of the conduit boundary controls (W951 if below either zone; W973 if absent when approved)
# protocols: [Modbus/TCP, OPC-UA]
# implementedBy: [SC-FIREWALL-001]   # SecurityControl ids / architecture qnames
---

The communication channel between the two zones and its boundary controls.
"#,
        "reviewrecord" => r#"---
type: ReviewRecord
id: RR-PREFIX-001
name: "Software Architecture Review — Sprint N"
status: closed          # open | closed | waived
reviewType: design_review   # design_review | requirements_review | hazard_review |
                            #   test_readiness_review | inspection | walk_through
reviewDate: "2026-01-01"
# reviewedBy: [alice, bob]
# recordedAt: "https://github.com/<org>/<repo>/pull/<n>"   # thin pointer to the review
reviews:                # ≥1 element qnames / stable IDs covered by this review
  - REQ-PREFIX-001
# items:
#   - id: RID-001
#     description: "Action item description."
#     disposition: closed   # open | closed | not_applicable
#     closedBy: REQ-PREFIX-002
# recurs: P1Y             # a periodic review (an audit): the next occurrence is a new ReviewRecord with
# repeats: RR-PREFIX-000  #   `repeats:` naming the first; the latest closed reviewDate of the chain is the done date
---

Summary of the review and its outcome (discussion lives in the linked `recordedAt` review).
"#,
        "architecturerule" => r#"---
type: ArchitectureRule
id: AR-PREFIX-001
name: "The hardware trip path does not depend on software"
kind: forbid-dependency    # forbid-dependency | independence
from: {tag: protection-hw}     # package (qname prefix) | tag | domain | stereotype — ANDed
to: {domain: software}
# via: [connections, typedBy, allocations]   # which edge sources count (default: these three; also performs, operations)
# severity: error          # error | warning
# status: draft            # a draft rule is not evaluated
---

Why the architecture must hold this: the claim it protects and where it comes from.
"#,
        "tradestudy" => r#"---
type: TradeStudy
id: TRD-PREFIX-001
name: "..."
status: draft   # draft | review | complete
# objective: REQ-PREFIX-001     # the Requirement this study informs
# decision: ADR-PREFIX-001      # the ADR recording the selected alternative
criteria:
  - name: latency
    weight: 0.5          # relative weight in [0,1]; need not sum to 1 (tool normalises)
    direction: minimize  # maximize | minimize
    unit: ms
  - name: cost
    weight: 0.5
    direction: minimize
    unit: USD
alternatives:
  - name: OptionA
    # element: Physical::OptionA   # optional modeled element
  - name: OptionB
scores:
  - { alternative: OptionA, criterion: latency, score: 10 }
  - { alternative: OptionA, criterion: cost,    score: 5 }
  - { alternative: OptionB, criterion: latency, score: 20 }
  - { alternative: OptionB, criterion: cost,    score: 3 }
---

What this trade study evaluates and why.
"#,
        "partdef" => r#"---
type: PartDef
name: MyPartDef
# supertype: SomePackage::SomeParent
# domain: system
# satisfies: [REQ-PREFIX-001]
# linkProvenance:   # how a link was asserted, keyed by its target (link-review record; needed for links an agent adds
#   REQ-PREFIX-001: {method: agent, by: agent-7, date: 2026-01-31}   # under [traceability] require_reviewed_links)
# isAbstract: false
# realisedAt: compile    # the latest stage its code accepts a variability decision: compile (#ifdef) | load (read at boot) | runtime; E765/W758/E766 against what it consumes
# features:
#   - name: myPort
#     type: Port
#     typedBy: Interfaces::MyPortDef
#     direction: in
#   - name: subPart
#     type: Part
#     typedBy: SomePackage::SomePartDef
#   - name: maxPayload      # an attribute with a value: other bodies cite it as
#     value: 2500           # {{MyPartDef.maxPayload}} instead of copying 2500
#     unit: g
---

Description of this part definition.
"#,
        "part" => r#"---
type: Part
name: myPart
typedBy: SomePackage::SomePartDef
# multiplicity: "1"
# subsets: [someFeature]   # as a child of a usage: counts for its owner's part feature someFeature (W685/W686)
# isComplete: true         # every mandatory attribute, reference and part it inherits is given (W685)
# realisedAt: load         # overrides the stage of its typedBy: definition (GH #616)
# domain: system
# satisfies:
#   - REQ-PREFIX-001
---

Description of this part usage.
"#,
        "portdef" => r#"---
type: PortDef
name: MyPortDef
# direction: in
# conjugates: Interfaces::MyPortDef
# features:
#   - name: signal
#     type: Attribute
#     typedBy: ScalarValues::Real
#     direction: in
# operations:
#   - name: read
#     returnType: ScalarValues::Boolean
---

Description of this port definition.
"#,
        "port" => r#"---
type: Port
name: myPort
typedBy: Interfaces::MyPortDef
# direction: in
# isConjugated: false
# multiplicity: "1"
---

Description of this port usage.
"#,
        "connectiondef" => r#"---
type: ConnectionDef
name: MyConnectionDef
# supertype: Interfaces::SomeConnectionDef
# ends:
#   - typedBy: Interfaces::MyPortDef
#     direction: in
#   - typedBy: Interfaces::MyPortDef
#     direction: out
---

Description of this connection definition.
"#,
        "connection" => r#"---
type: Connection
name: myConnection
typedBy: Interfaces::MyConnectionDef
connections:
  - from: partA::outPort
    to: partB::inPort
---
"#,
        "interfacedef" => r#"---
type: InterfaceDef
name: MyInterfaceDef
# features:
#   - name: dataIn
#     type: Port
#     typedBy: Interfaces::MyPortDef
#     direction: in
# implementedBy: include/my_interface.h   # path to header/IDL/source that defines this contract
# realisedAt: compile    # the latest stage its code accepts a variability decision: compile (#ifdef) | load (read at boot) | runtime; E765/W758/E766 against what it consumes
---

Description of this interface definition.
"#,
        "actiondef" => r#"---
type: ActionDef
name: MyActionDef
# supertype: Actions::SomeActionDef
# parameters:
#   - name: input
#     typedBy: ScalarValues::Real
#     direction: in
# returnType: ScalarValues::Real
---

Description of this action definition.
"#,
        "constraintdef" => r#"---
type: ConstraintDef
name: MyConstraintDef
# parameters:
#   - name: value
#     typedBy: ScalarValues::Real
# expression: "value > 0.0"
---

Description of this constraint definition.
"#,
        "calculationdef" => r#"---
type: CalculationDef
name: MyCalculationDef
# buildVar: MY_RESULT      # export the result to build-config; read at the build stage ([variability] build_stage, default compile)
# returnType: ScalarValues::Real
# parameters:
#   - name: input
#     typedBy: ScalarValues::Real
#     direction: in
---

Description of this calculation definition.
"#,
        "plantdef" => r#"---
type: PlantDef
name: MyPlant
parameters:                  # constants with their unit
  - {name: k, value: "1"}
  - {name: tau, value: "200 ms"}
inputs:                      # written by a composite binding
  - {name: u}
outputs:                     # read by a composite binding (at least one)
  - {name: y}
states:                      # the initial value fixes the dimension
  - {name: x, value: "0"}
equations:                   # der(state) = expression, output := expression
  - "der(x) = (k * u - x) / tau"
  - "y := x"
# method: rk4                # or euler
# maxStep: "1 ms"            # longest integration sub-step
---

A first-order lag. A part becomes this plant with `plant: MyPlant`; the composite sets `plantStep:`.
"#,
        "statedef" => r#"---
type: StateDef
name: MyStateDef
subStates:
  - name: Idle
    isInitial: true          # exactly one initial state per region (W073/W074)
    transitions:             # nested: the enclosing state is the implicit source
      - target: Active
        accept: Signals::StartCommand     # accept: <item def> or {payload:, via:}
  - name: Active
    # entryAction: Actions::MyEntryAction
    # doAction: Actions::MyDoAction
    transitions:
      - target: Fault
        accept:
          payload: Signals::ErrorSignal
        guard: "errorCount > 0"
        # effect: Actions::RecordFault
        # appliesWhen: Features::X     # on a transition or a sub-state: only in the products with X
  - name: Fault
transitions:                 # top-level form: `source:` is required here
  - source: Fault
    target: Idle
    accept: Signals::ResetCommand
    # guard: "..."
    # effect: Actions::ClearFault
---

Description of this state machine. Transitions use the canonical SysML v2 keys
`source`/`target`/`accept`/`guard`/`effect` (§22.1); the old `from`/`to`/`trigger`
keys are deprecated (W075).
"#,
        "flowdef" => r#"---
type: FlowDef
name: MyFlowDef
itemType: Items::MyItemDef
---

Description of this flow definition.
"#,
        "enumerationdef" => r#"---
type: EnumerationDef
name: MyEnumerationDef
values:
  - VALUE_ONE
  - VALUE_TWO
  - VALUE_THREE
---

Description of this enumeration.
"#,
        "usecasedef" => r#"---
type: UseCaseDef
name: MyUseCaseDef
actors:
  - Operator
refines:                     # the requirement(s) this use case elaborates (W307)
  - REQ-PREFIX-001
# includes:
#   - UseCases::SomeOtherUseCase
# subActions:                  # optional action flow, as on an ActionDef (spec §8.12.1)
#   - {name: step1, kind: PerformAction}
# successionConnections:
#   - {after: start, before: step1}
#   - {after: step1, before: done}
---

Description of this use case.
"#,
        "requirementdef" => r#"---
type: RequirementDef
name: MyRequirementDef
# supertype: Requirements::SomeRequirementDef
---

Description of this requirement definition.
"#,
        "allocationdef" => r#"---
type: AllocationDef
name: MyAllocationDef
---

Description of this allocation definition.
"#,
        "allocation" => r#"---
type: Allocation
name: MyAllocation
allocatedFrom: Software::MySwComponent
allocatedTo: Hardware::MyHwComponent
---
"#,
        "viewdef" => r#"---
type: ViewDef
name: MyViewDef
# viewpoint: Viewpoints::SystemsEngineerViewpoint
# expose:
#   - SomePackage::SomeElement
---

Description of this view.
"#,
        "viewpointdef" => r#"---
type: ViewpointDef
name: MyViewpointDef
stakeholders:
  - Systems Engineer
concerns:
  - System structure
  - Interface definition
---

Description of this viewpoint.
"#,
        "metadatadef" => r#"---
type: MetadataDef
name: MyMetadataDef
annotates:
  - PartDef
# features:
#   - name: value
#     typedBy: ScalarValues::String
---

Description of this metadata definition.
"#,
        "package" => r#"---
type: Package
name: MyPackage
# exports: [FEAT-X, Features::X.param]   # on a feature catalogue: what an upper tier may name (E524/E525, §14.7)
---

Description of this package.
"#,
        "featuredef" => r#"---
type: FeatureDef
id: FEAT-MYFEATURE-001
name: MyFeatureDef
groupKind: optional
# status: active          # lifecycle: proposed | active (default) | deprecated | retired (in no product; E246 if a Configuration selects it)
# replacedBy: [Features::NewFeatureDef]   # on a deprecated or retired feature: its successor (E258); W236 tells its products
# cardinality: "1"
# parentFeature: Features::ParentFeatureDef
# excludes:
#   - Features::ConflictingFeatureDef
# requires:               # a feature this one needs (also a FeatureDef of a subConfigurations: lower tier)
#   - Features::NeededFeatureDef
# parameters:
#   - name: myParam
#     type: integer
#     range: "1..100"
#     default: 10
#     buildVar: MY_PARAM   # emitted by build-config when feature is selected
#     drives: [Features::OtherFeatureDef.otherParam]   # parameters that take this one's value
# buildExports:            # optional: build variables driven by this feature
#   - var: ENABLE_MYFEATURE
#     whenSelected: 1      # value when selected (default: 1)
#     whenDeselected: 0    # omit this line to suppress the var when deselected
---

Description of this feature definition.
"#,
        "featuremodel" => r#"---
type: FeatureModel
name: Features
# Whole feature model authored as one flat sheet (REQ-TRS-FM-005), exploded
# into ordinary FeatureDef elements — an alternative to one file per feature.
# Each entry's `name:` is a DOT-separated path relative to this sheet, not a
# single basic name: "Platform.CortexM" explodes to qname
# Features::Platform::CortexM (the exploded element's own `name:` becomes just
# "CortexM" — the leaf). An ancestor path prefix needs no entry of its own.
# `id:` is optional here (unlike a plain per-file FeatureDef, still mandatory
# there) — omitted, it's derived from the dotted name (e.g. FEAT-PLATFORM-
# CORTEXM below); give an entry an explicit id: only where it needs to survive
# a rename.
featureTree:
  - name: Platform
    mandatory: true          # every product has a platform...
    groupKind: alternative   # ...and picks exactly one child (XOR)
    doc: "Optional prose — becomes this entry's Markdown body."
  - name: Platform.CortexM
    groupKind: optional
  - name: Platform.RiscV
    groupKind: optional
  - name: Wdt
    id: FEAT-WDT-LEGACY      # explicit id: overrides derivation
    groupKind: optional
    parameters:
      - { name: timeoutMs, type: ScalarValues::Integer, range: "10..=5000" }

# Cross-tree requires/excludes edges, kept as one reviewable section instead
# of scattered across featureTree: entries (inline requires:/excludes: on an
# entry above still works too — this is additive). `feature`/`requires`/
# `excludes` resolve the same way: containing "::" = absolute qname; starting
# with "FEAT" = stable id; otherwise a dotted path relative to this sheet.
crossTreeConstraints:
  - feature: Wdt
    requires: [Platform.CortexM]

# Cross-feature numeric constraints (§9.7) now belong directly on this sheet
# too, instead of only on a plain Package _index.md:
# parameterConstraints:
#   - id: PC-EXAMPLE
#     expression: "Features::Wdt.timeoutMs <= 5000"
#     appliesWhen: Features::Wdt
#     severity: error
---

Description of this feature model.
"#,
        "itemdef" => r#"---
type: ItemDef
name: MyItemDef
# supertype: Items::SomeItemDef
# features:
#   - name: mass
#     typedBy: ScalarValues::Real
---

Description of this item definition.
"#,
        "item" => r#"---
type: Item
name: myItem
typedBy: Items::MyItemDef
# multiplicity: "1"
---

Description of this item usage.
"#,
        "interface" => r#"---
type: Interface
name: myInterface
typedBy: Interfaces::MyInterfaceDef
# implementedBy: src/my_interface.c   # path to source artifact implementing this interface
---

Description of this interface usage.
"#,
        "action" => r#"---
type: Action
name: myAction
typedBy: Actions::MyActionDef
# subActions:
#   - name: step1
#     typedBy: Actions::Step1
---

Description of this action usage.
"#,
        "attributedef" => r#"---
type: AttributeDef
name: MyAttributeDef
# supertype: ScalarValues::Real
# range: "0..250"           # or [lo, hi), (lo, hi]; `*` for an open end: "[0, *)", "(*, 85]", "0..*" (E680)
# unit: kg
---

Description of this attribute definition.
"#,
        "configuration" => r#"---
type: Configuration
id: CONF-PREFIX-001
name: "My variant configuration"
status: draft
featureModel: Features::MyFeatureDef
# features: a map of <FeatureDef qualified name>: true/false (§9.8).
# This is the only selection syntax honored by `matrix` and appliesWhen eval.
# Name only the choices: a parent of a selected feature and a mandatory member
# of a selected parent are selected without an entry (`show` marks them).
features:
  Features::FeatureA: true
  Features::FeatureB: false
# parameterBindings:          # bind FeatureDef parameter values for this variant
#   Features::MyFeature.myParam: 42
# derivedFrom: CONF-BASE-001  # inherit an approved base's features and parameterBindings (§9.8)
# overrides:                  # with derivedFrom: the inherited decisions this one changes on
#   - Features::FeatureB      # purpose (W234 if undeclared; a staged base's decision is E754)
# buildOverrides:             # optional: config-level build variable overrides
#   PRODUCT_VARIANT: "premium"  # applied last by build-config; wins on collision
#   VERSION_STRING: "2.0.0"
---

Description of this configuration.
"#,
        "verificationcasedef" => r#"---
type: VerificationCaseDef
name: MyVerificationCaseDef
# subject: SomePackage::SomeElement
# returnType: ScalarValues::Boolean
---

Description of this verification case definition.
"#,
        "verificationcase" => r#"---
type: VerificationCase
name: myVerificationCase
typedBy: Verification::MyVerificationCaseDef
# verifies:
#   - REQ-PREFIX-001
---

Description of this verification case.
"#,
        "analysiscasedef" => r#"---
type: AnalysisCaseDef
name: MyAnalysisCaseDef
# subject: SomePackage::SomeElement
# returnType: ScalarValues::Real
---

Description of this analysis case definition.
"#,
        "analysiscase" => r#"---
type: AnalysisCase
name: myAnalysisCase
typedBy: Analysis::MyAnalysisCaseDef
---

Description of this analysis case usage.
"#,
        "diagram" => r#"---
type: Diagram
name: MyDiagram
diagramKind: IBD
subject: SomePackage::SomeElement
# svgMode: companion      # for Syscribe native SVG rendering
# svgFile: ./MyDiagram.svg
# pumlMode: companion      # for PlantUML source generation (syscribe plantuml)
# pumlFile: ./MyDiagram.puml
shapes:
  - id: shape-a
    ref: SomePackage::PartA
edges: []
---

Describe the purpose and scope of this diagram.

Each `shapes:`/`edges:` id must match an `id` attribute in the inline SVG, and vice versa (W406/W407):

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="220" height="80">
  <rect id="shape-a" x="10" y="10" width="160" height="50" fill="none" stroke="black"/>
</svg>
```

<!-- When using pumlMode: companion, add an img tag pointing to the anticipated SVG:
<img src="./MyDiagram.svg" alt="MyDiagram" width="100%"/>
-->
"#,
        "view" => r#"---
type: View
name: myView
typedBy: Views::MyViewDef
expose:
  - SomePackage::SomeElement
# A table for a document (`syscribe help view`): uncomment and adapt.
# columns:
#   - {field: ref, heading: Element}
#   - {field: name, heading: Name}
#   - {field: status, heading: Status, empty: "—"}
# sort: [ref]
# caption: "Elements"
---

Description of this view.
"#,
        "metadata" => r#"---
type: Metadata
name: myMetadata
typedBy: MetadataTypes::MyMetadataDef
# value: "..."
---
"#,
        "calculation" => r#"---
type: Calculation
name: myCalculation
typedBy: Calculations::MyCalculationDef
---

Description of this calculation usage.
"#,
        "constraint" => r#"---
type: Constraint
name: myConstraint
typedBy: Constraints::MyConstraintDef
---
"#,
        "librarypackage" => r#"---
type: LibraryPackage
name: MyLibraryPackage
---

Description of this library package.
"#,
        "namespace" => r#"---
type: Namespace
name: MyNamespace
---

Description of this namespace.
"#,
        "dependency" => r#"---
type: Dependency
name: myDependency
# dependsOn: SomePackage::SomeElement
---
"#,
        "usecase" => r#"---
type: UseCase
name: myUseCase
typedBy: UseCases::MyUseCaseDef
actors:
  - Operator
---

Description of this use case usage.
"#,
        "state" => r#"---
type: State
name: myState
typedBy: States::MyStateDef
---
"#,
        "enumeration" => r#"---
type: Enumeration
name: myEnumeration
typedBy: Enumerations::MyEnumerationDef
---
"#,
        "faulttree" => r#"---
type: FaultTree
id: FT-PREFIX-001
name: "Fault tree for [undesired top event]"
status: draft
topEvent: SG-PREFIX-001     # SafetyGoal this tree analyses
# missionTime: "1e9 h"
---

Describe the analysis scope and methodology.

# Directory layout — gates and events must be nested UNDER the FaultTree:
#
#   Safety/FTA/
#     FT-PREFIX-001.md              ← this file
#     FT-PREFIX-001/
#       FTG-PREFIX-001.md           ← top gate
#       FTG-PREFIX-002.md
#       FTE-PREFIX-001.md
#
# W900 fires if no FaultTreeGate or FaultTreeEvent are found as children
# (i.e. qualified names starting with Safety::FTA::FT-PREFIX-001::).
"#,
        "faulttreegate" => r#"---
type: FaultTreeGate
id: FTG-PREFIX-001
name: "OR gate — [description]"
gateType: OR                # AND | OR | XOR | NOT | inhibit
inputs:
  - FTG-PREFIX-002          # child gate (id or qname)
  - FTE-PREFIX-001          # or leaf event (id or qname)
# probability: 1.2e-7       # optional; computed from inputs
---

# Place this file inside the FaultTree's subdirectory:
#   Safety/FTA/FT-PREFIX-001/FTG-PREFIX-001.md
"#,
        "faulttreeevent" => r#"---
type: FaultTreeEvent
id: FTE-PREFIX-001
name: "[Component] [failure description]"
eventKind: basic            # basic | undeveloped | house
# ref: Package::Component   # model element this failure belongs to
# failureRate: 1.0e-9       # failures per hour (basic events)
# probability: 1.0e-6
---

# Place this file inside the FaultTree's subdirectory:
#   Safety/FTA/FT-PREFIX-001/FTE-PREFIX-001.md
"#,
        "attacktree" => r#"---
type: AttackTree
id: AT-PREFIX-001
name: "Attack tree for [ThreatScenario]"
status: draft
threatRef: TS-PREFIX-001     # ThreatScenario this tree substantiates (E917)
---

Describe the attack path analysis scope (ISO/SAE 21434 §15.7).

# Directory layout — gates and steps must be nested UNDER the AttackTree:
#
#   Security/Attacks/
#     AT-PREFIX-001.md              ← this file
#     AT-PREFIX-001/
#       ATG-PREFIX-001.md           ← root gate
#       ATG-PREFIX-002.md
#       ATS-PREFIX-001.md           ← leaf step
#
# W036 fires if no AttackTreeGate or AttackStep are found as children.
# W035 fires if the rolled-up feasibility disagrees with the ThreatScenario.
"#,
        "attacktreegate" => r#"---
type: AttackTreeGate
id: ATG-PREFIX-001
name: "OR gate — [description]"
gateType: OR                # AND (sequential path) | OR (alternatives)
inputs:
  - ATG-PREFIX-002          # child gate (id or qname)
  - ATS-PREFIX-001          # or leaf step (id or qname)
---

# Place this file inside the AttackTree's subdirectory:
#   Security/Attacks/AT-PREFIX-001/ATG-PREFIX-001.md
# Roll-up: AND = min of inputs (weakest link); OR = max of inputs (easiest path).
"#,
        "attackstep" => r#"---
type: AttackStep
id: ATS-PREFIX-001
name: "[Attacker action / sub-goal]"
attackFeasibility: medium   # high | medium | low | very_low
---

# Place this file inside the AttackTree's subdirectory:
#   Security/Attacks/AT-PREFIX-001/ATS-PREFIX-001.md
"#,
        "fmeasheet" => r#"---
type: FMEASheet
id: FMEA-PREFIX-001
name: "FMEA — [system or component name]"
status: draft
entries:
  - id: FM-PREFIX-001
    ref: Package::Component
    failureMode: "Loss of output signal"
    effect: "No command issued"
    cause: "Software exception in main loop"
    fmeaSeverity: 9         # 1–10
    occurrence: 3           # 1–10
    detection: 4            # 1–10
    # rpn: 108              # computed automatically as S×O×D if omitted
    recommendedAction: "Add watchdog monitor"
    # satisfies: REQ-PREFIX-001
  - id: FM-PREFIX-002
    ref: Package::SensorA
    failureMode: "Stuck-at-high output"
    effect: "False positive reading"
    cause: "Hardware fault"
    fmeaSeverity: 7
    occurrence: 2
    detection: 6
    recommendedAction: "Add redundant sensor cross-check"
---

## Scope

Describe the system boundary and assumptions for this FMEA.
"#,
        "baseline" => r#"---
type: Baseline
id: BL-PREFIX-001             # BL-* (need not end in a number, e.g. BL-2026-07)
name: "Release [x.y] baseline"
status: draft                 # draft | approved | released | superseded
date: "2026-01-31"
approver: "[reviewer]"
gitTag: REL-PREFIX-001        # version-control tag — distinct from the BL-* id
gitCommit: "[commit captured by baseline create]"
frozenScope:                  # any combination; omit for the whole model
  package: Requirements
  # config: CONF-PREFIX-001   # freeze a projected product-line variant
  # closureFrom: [REQ-PREFIX-001]
  # types: [Requirement, TestCase]
  # status: [approved]
  # tags: [release]
seal:                         # generated — do not hand-edit
  aggregateHash: "blake3:[computed by baseline create]"
  elementCount: 0
  manifest: baselines/BL-PREFIX-001.manifest.json
# supersedes: BL-PREFIX-000
---

Release baseline. Prefer `syscribe baseline create --tag <tag> [--frozen-scope ...]`,
which computes the seal and writes the manifest; this skeleton documents the fields
it writes.
"#,
        // Not an element type: the local half of an imported requirement or package
        // (ADR-SYS-OVERLAY-001), merged into its read-only base file at load time.
        "overlay" => r#"---
type: Overlay
overlays: REQ-IMP-001         # the base: an imported requirement's stable id
                              # (an imported package: its qualified name, file = mirrored _index.md)
# baseHash: blake3:<hex>      # written by Syscribe (set / applies-when / import-reqif create the
                              # overlay with it; `overlay accept` refreshes it) — never hand-edit;
                              # without it the overlay is "unbaselined" and W570 never fires
# Local fields only — the source owns type, id, name, extRef, origin, sourceStatus and the
# body (setting one here is E572; a local field in the base file is E574):
status: draft                 # this model's lifecycle; draft when no overlay sets it
# reqClass: stakeholder       # stakeholder | system | derived
# reqDomain: software         # system | hardware | software
# appliesWhen: FEAT-PREFIX    # product-line condition
# derivedFrom: [REQ-PARENT-001]
# breakdownAdr: ADR-PREFIX-001
# tags: [oem]
---

Local notes: shown after the source text, never instead of it, and searched by `find`.
Not part of the suspect projection. Prefer writing the fields with
`syscribe set REQ-IMP-001 status=approved` or `syscribe applies-when REQ-IMP-001 --set FEAT-X`,
which create this file (default `Overlays/<package path>/<id>.md`, `[overlays] dir`)
with its baseHash. Never edit a file under the `importedFrom:` package.
"#,
        "occurrencedef" => r#"---
type: OccurrenceDef
name: MyOccurrenceDef
# supertype: Occurrences::Occurrence
# timeSlices:
#   - name: operatingPhase
#     typedBy: Parts::MyPartDef
#     isPortion: true
---

Description of this occurrence definition (a thing with temporal extent).
"#,
        "occurrence" => r#"---
type: Occurrence
name: myOccurrence
typedBy: Occurrences::MyOccurrenceDef
---

Description of this occurrence usage.
"#,
        "eventoccurrencedef" => r#"---
type: EventOccurrenceDef
name: MyEventOccurrenceDef
---

Description of this momentary (zero-duration) event occurrence definition.
"#,
        "eventoccurrence" => r#"---
type: EventOccurrence
name: myEventOccurrence
typedBy: Events::MyEventOccurrenceDef
# direction: in               # in = observed, out = emitted
---

Description of this event occurrence usage.
"#,
        "individualdef" => r#"---
type: IndividualDef
name: MyIndividualDef
# supertype: Parts::MyPartDef
---

Description of this individual definition (a specific, uniquely identified thing).
"#,
        "individual" => r#"---
type: Individual
name: myIndividual
typedBy: Individuals::MyIndividualDef
isIndividual: true
---

Description of this specific individual.
"#,
        "concerndef" => r#"---
type: ConcernDef
name: MyConcernDef
# subject: Parts::MyPartDef
# stakeholders:
#   - Stakeholders::MyStakeholder
---

Description of this stakeholder concern.
"#,
        "concern" => r#"---
type: Concern
name: myConcern
typedBy: Concerns::MyConcernDef
---

Description of this concern usage.
"#,
        "casedef" => r#"---
type: CaseDef
name: MyCaseDef
# subject: Parts::MyPartDef
---

Description of this case definition.
"#,
        "case" => r#"---
type: Case
name: myCase
typedBy: Cases::MyCaseDef
---

Description of this case usage.
"#,
        "successiondef" => r#"---
type: SuccessionDef
name: MySuccessionDef
---

Description of this succession definition (an ordering between occurrences).
"#,
        "succession" => r#"---
type: Succession
name: mySuccession
typedBy: Successions::MySuccessionDef
---

Description of this succession usage. Ordering inside an action is usually
written inline as `successionConnections:` (`after:`/`before:`) on the action.
"#,
        "renderingdef" => r#"---
type: RenderingDef
name: MyRenderingDef
---

Description of this rendering method for views.
"#,
        "rendering" => r#"---
type: Rendering
name: myRendering
typedBy: Renderings::MyRenderingDef
---

Description of this rendering usage.
"#,
        "attribute" => r#"---
type: Attribute
name: myAttribute
typedBy: ScalarValues::Real
# unit: SI::kg
# value: 0.0
---

Description of this attribute usage. Simple attributes are usually declared
inline in the owner's `features:` list instead.
"#,
        "flow" => r#"---
type: Flow
name: myFlow
typedBy: Flows::MyFlowDef
---

Description of this flow usage. Flows between ports are usually declared inline
as `flowConnections:` on the owning part.
"#,
        "exhibitstate" => r#"---
type: ExhibitState
name: myExhibitState
typedBy: States::MyStateDef
---

Description of this exhibited state usage (a part exhibiting a state machine).
"#,
        "bindingconnector" => r#"---
type: BindingConnector
name: myBinding
---

Description of this binding connector. Bindings are usually declared inline as
`bindingConnections:` on the owning part.
"#,
        "fmeaentry" => return None,
        "tarasheet" => r#"---
type: TARASheet
id: TARA-PREFIX-001
name: "TARA — [system or asset name]"
status: draft
damageTable:
  - id: DS-PREFIX-010
    name: "Unauthorized [action] enables [damage]"
    damageSeverity: major     # severe | major | moderate | negligible
    impactCategories:
      - safety                # safety | financial | operational | privacy
    hazardRef: HE-PREFIX-001  # required for a safety impact (W030)
threatTable:
  - id: TS-PREFIX-010
    name: "Attacker [action] via [attack surface]"
    attackFeasibility: medium # high | medium | low | very_low
    attackVector: network     # network | adjacent | local | physical
    damageScenarios:
      - DS-PREFIX-010
goalTable:
  - id: CSG-PREFIX-010
    name: "Ensure [security property] of [asset]"
    # risk = severity + feasibility: major + medium = high → at least CAL3 (W032);
    # a severe damage or high feasibility would make it critical → CAL4.
    calLevel: CAL3            # CAL1 | CAL2 | CAL3 | CAL4
    securityProperty: integrity # confidentiality | integrity | availability | authenticity
    threatScenarios:
      - TS-PREFIX-010
controlTable:
  - id: SC-PREFIX-010
    name: "Implement [control mechanism]"
    controlType: prevention   # prevention | detection | response | recovery
    implementsGoals:
      - CSG-PREFIX-010
---

## Scope

Describe the system boundary, assets in scope, and assumptions for this TARA.

## Methodology

Reference the threat modelling approach used (e.g. STRIDE, PASTA, TARA per ISO/SAE 21434).
"#,
        "hazardousevent" => r#"---
type: HazardousEvent
id: HE-PREFIX-001
name: "Loss of [function] during [operating scenario]"
status: draft
# ── ISO 26262 HARA parameters ──────────────────────────────────────────────
# severity: S3         # S0 no injury | S1 light | S2 severe | S3 life-threatening
# exposure: E4         # E0 incredibly unlikely … E4 high probability
# controllability: C2  # C0 controllable | C1 simply | C2 normally | C3 uncontrollable
# asilLevel: D         # derived from S×E×C; can also be set directly
# operationalSituation: "Vehicle traveling >80 km/h on curved road"
# ── IEC 61508 risk graph parameters (use instead of S/E/C for non-automotive) ──
# consequence: Cc      # Ca slight | Cb serious | Cc death of one | Cd death of several
# freqExposure: Fb     # Fa rare/unlikely | Fb frequent/likely
# avoidance: Pb        # Pa possible | Pb barely possible
# demandRate: W3       # W1 very slight | W2 slight | W3 relatively high
---

Describe the hazardous situation: what goes wrong, under what conditions, and what harm could result.

## Rationale

Why this event was identified in the HARA.
"#,
        "safetygoal" => r#"---
type: SafetyGoal
id: SG-PREFIX-001
name: "Prevent [hazard] to avoid [harm]"
status: draft
# ── Integrity level — choose one standard ─────────────────────────────────
asilLevel: D           # ISO 26262: A | B | C | D
# silLevel: 2          # IEC 61508: 1 | 2 | 3 | 4
# plLevel: d           # ISO 13849-1: a | b | c | d | e
# ──────────────────────────────────────────────────────────────────────────
# safeState: "Controlled stop with residual braking"
# ftti: "100ms"
hazardousEvents:
  - HE-PREFIX-001
---

The system shall avoid [hazard] in all driving situations.

## Rationale

Why this safety goal derives from the listed hazardous events.
"#,
        "asset" => r#"---
type: Asset
id: ASSET-PREFIX-001
name: "What is being protected"
status: draft
cybersecurityProperties:  # confidentiality | integrity | availability | authenticity
  - integrity
assetOwner: Pkg::Subpkg::Component   # optional: owning architecture element (qname/id)
relatedSafetyGoal: SG-PREFIX-001     # optional: SafetyGoal ref for safety<->security co-engineering
---

Describe the asset (ISO/SAE 21434 §15.3) and why its cybersecurity properties matter.
"#,
        "damagescenario" => r#"---
type: DamageScenario
id: DS-PREFIX-001
name: "Unauthorized [action] enables [damage]"
status: draft
damageSeverity: major     # severe | major | moderate | negligible
impactCategories:
  - safety                # safety | financial | operational | privacy
hazardRef: HE-PREFIX-001  # required for a safety impact (W030): HazardousEvent/SafetyGoal
assets:                   # optional: Asset(s) this scenario damages (§15.3 -> §15.4 trace)
  - ASSET-PREFIX-001
---

Describe what damage could occur and to whom.
"#,
        "threatscenario" => r#"---
type: ThreatScenario
id: TS-PREFIX-001
name: "Attacker [action] via [attack surface]"
status: draft
attackFeasibility: medium  # high | medium | low | very_low
attackVector: network      # network | adjacent | local | physical
damageScenarios:
  - DS-PREFIX-001
---

Describe how the threat could be realized and which damage scenarios it enables.
"#,
        "cybersecuritygoal" => r#"---
type: CybersecurityGoal
id: CSG-PREFIX-001
name: "Ensure [security property] of [asset]"
status: draft
calLevel: CAL3            # CAL1 | CAL2 | CAL3 | CAL4
securityProperty: integrity # confidentiality | integrity | availability | authenticity
threatScenarios:
  - TS-PREFIX-001
---

The [asset] shall maintain [security property] against the identified threat scenarios.
"#,
        "securitycontrol" => r#"---
type: SecurityControl
id: SC-PREFIX-001
name: "Implement [control mechanism]"
status: draft
controlType: prevention   # prevention | detection | response | recovery
implementsGoals:
  - CSG-PREFIX-001
# satisfies: REQ-SEC-PREFIX-001
---

Describe the security control mechanism, its scope, and how it implements the referenced cybersecurity goals.

## Architecture allocation

Record which component implements this control by adding `allocatedFrom:` to
the implementing `Part` or `PartDef` (the architecture element holds the
reference, keeping the link OSLC-compliant):

```yaml
# In Package/Component.md
type: PartDef
allocatedFrom: SC-PREFIX-001   # this component implements this security control
```
"#,
        "confirmationmeasure" => r#"---
type: ConfirmationMeasure
id: CM-PREFIX-001
name: "Independent functional-safety assessment of [work product]"
status: planned          # planned | in_progress | completed
measureType: functional_safety_assessment
# measureType options:
#   confirmation_review | functional_safety_audit |
#   functional_safety_assessment | cybersecurity_assessment
independenceLevel: I3    # I1 | I2 | I3
confirms:
  - SG-PREFIX-001        # SafetyGoal | CybersecurityGoal | HazardousEvent | Requirement |
                         # FaultTree | FMEASheet | TARASheet | ADR | Argument | TestPlan | Allocation
---

Record the confirmation measure: who performs it, with what independence (I1–I3),
and which work products it confirms (ISO 26262-2 §6 / ISO/SAE 21434 §7).

An ASIL D SafetyGoal/Requirement requires an I3 `functional_safety_assessment`;
a CAL4 CybersecurityGoal requires an I3 `cybersecurity_assessment` (else W039).
"#,
        "vulnerabilityreport" => r#"---
type: VulnerabilityReport
id: VR-PREFIX-001
name: "Stack buffer overflow in [component]"
status: open              # open | mitigated | accepted | resolved
# cvssScore: 8.1
# cveId: CVE-2024-12345
affectedElements:
  - Package::Component
mitigatedBy:
  - SC-PREFIX-001
---

## Summary

Describe the vulnerability, its root cause, and potential impact.

## Reproduction

Steps to reproduce (if applicable).

## Mitigation

How the vulnerability is being addressed.
"#,
        "argument" => r#"---
type: Argument
id: ARG-PREFIX-001
name: "Argue that [claim]"
status: draft
argumentType: strategy   # claim | strategy | solution
supports: SG-PREFIX-001  # the SafetyGoal or parent Argument this argues for
evidence:                # Requirement / TestCase / sub-Argument / AssumptionOfUse refs
  - REQ-PREFIX-001
  - TC-PREFIX-001
---

A GSN node in the safety case. Describe the claim/strategy and how the listed
evidence discharges it. Render the full tree with `syscribe safety-case`.
"#,
        "assumptionofuse" => r#"---
type: AssumptionOfUse
id: AOU-PREFIX-001
name: "Integrator provides [application condition]"
status: draft
appliesTo:
  - SG-PREFIX-001  # SafetyGoal / Argument / Requirement this SRAC constrains
---

A safety-related application condition (SRAC): a constraint the integrator must
honour for the referenced goal/argument/requirement to hold.
"#,
        "document" => r#"---
type: Document
name: DesignDescription
status: draft                             # a non-draft Document's template must exist (W505)
template: repo:doc/main.tex.tmpl          # the template it is rendered from (`syscribe help doc`)
# rendered: repo:doc/build/main.tex       # default: beside the template, its name without .tmpl
# artefacts: [repo:doc/build/design-description.pdf]   # what LaTeX/Typst/pandoc make of it
# version: "0.1"
# audience: customer
# config: CONF-PREFIX-001                 # when the document is for one variant
---

What this document is for and who reads it. Build it with `syscribe doc build DesignDescription`;
`syscribe doc build DesignDescription --check` says when it is out of date.
"#,
        "testenvironment" => r#"---
type: TestEnvironment
id: TE-PREFIX-001
name: "[Cluster HIL rig]"
status: planned        # planned | available | retired
environmentKind: hil   # hil | bench | chamber | vehicle | simulation | other
capabilities: [CAN-FD, display-camera]
calibrationStatus: unknown   # valid | expired | unknown
calibrationDue: 2027-01-01
---

The rig a test runs on. Name it from a `TestCase` or `TestPlan` with `runsOn:`; list what
the test needs with `requiresCapabilities:` (`W891` when the rig lacks one).
"#,
        "term" => r#"---
type: Term
id: TERM-PREFIX-WORD
name: "rated power"            # the term as it is written in requirements
# synonyms: [nameplate power]  # other spellings that mean the same
# acronym: RP                  # the short form; counts as defined for W116
# avoid: [nominal power]       # words not to use for this concept (W117 names this term)
# status: approved             # draft | approved | deprecated
# replacedBy: TERM-PREFIX-NEW  # the preferred Term when this one is deprecated
---

The definition: what the term means in this project, precisely enough that a reviewer can
check a requirement that uses it. Where the word appears in a requirement the lint does not
report it as vague (`syscribe help glossary`).
"#,
        "glossary" => r#"---
type: Glossary
name: ProjectGlossary
terms:                         # each entry becomes a Term (id derived from name when omitted)
  - name: maximum power point tracking
    acronym: MPPT
    definition: Adjusting the operating voltage of a PV string to the point of maximum power.
  - name: normal band
    id: TERM-PREFIX-NORMAL-BAND   # optional; an explicit id wins
    synonyms: [normal operating band]
    avoid: [nominal range]
    definition: The voltage and frequency range inside which the unit stays connected.
---

What this glossary covers. Each `terms:` entry is a `Term`; `syscribe -m <root> glossary list` shows them.
"#,
        "residualrisk" => r#"---
type: ResidualRisk
id: RISK-PREFIX-001
name: "[Common-cause loss of both sensing chains]"
status: proposed             # proposed | accepted | mitigated | rejected
faultSet: [FTE-PREFIX-001, FTE-PREFIX-002]   # FMEA rows / fault-tree events, exactly as `inject` reports the set
goal: SG-PREFIX-001          # the SafetyGoal the defeated invariant protects
mitigatedBy: [REQ-PREFIX-001]
approvedBy: username         # required once accepted
reviewDate: 2026-01-01
expires: 2027-01-01          # W943 after this date (validate --as-of <date>; `due` lists it)
campaignHash: 0123456789ab   # the composite hash `inject` printed when the decision was taken (W942)
---

What was decided about a fault set the design does not survive in a recorded `inject` campaign, and why.
The failure rate of the set comes from the fault-tree events; it is not copied here.
"#,
        "safetymechanism" => r#"---
type: SafetyMechanism
id: SM-PREFIX-001
name: "[Frame CRC monitor]"
status: draft                 # draft | review | approved | retired
covers:                       # FMEAEntry / FaultTreeEvent / Requirement / SafetyGoal / HazardousEvent
  - FM-PREFIX-001
diagnosticCoverage: 0.99      # 0..1
latentDiagnosticCoverage: 0.9 # 0..1
reactionTime: 20 ms           # compared with the covered goal's FTTI (W894)
safeState: "[blank display]"
allocatedTo:
  - Architecture::PartA
---

A safety mechanism: what it detects or controls, with which coverage, and how fast it reacts.
List mechanisms with `syscribe mechanisms`.
"#,
        "dependentfailureanalysis" => r#"---
type: DependentFailureAnalysis
id: DFA-PREFIX-001
name: "Independence of [A] and [B]"
status: draft          # draft | review | approved | retired
analyses:              # the elements argued independent (at least two)
  - Architecture::PartA
  - Architecture::PartB
sharedResources:
  - resource: "[shared power rail / clock / memory / bus master]"
    kind: power        # power | clock | memory | bus | software | other
    initiators: ["[brown-out]"]
    couplingFactor: 0.1   # 0..1
    mitigation: "[how the coupling is controlled]"
---

Dependent failure analysis (ISO 26262-9 clause 7): why a common cause cannot take
out all the analysed elements at once. An `approved` analysis silences `W034` for
every pair of its `analyses`.
"#,
        _ => return None,
    };
    Some(out)
}

/// `template_str` with the `Requirement` id prefix resolved against the model's
/// `[ids.prefixes]` (REQ-TRS-TMPL-001, GH #246). `prefix` is an explicit choice and
/// must be `REQ` or a configured prefix; `None` defaults to the first configured
/// `Requirement` prefix, else the built-in `REQ`. Other types ignore both.
pub fn template_for_model(
    type_name: &str,
    model_root: &std::path::Path,
    prefix: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(base) = template_str(type_name) else {
        // A declared project element type (ADR-SYS-USERTYPE-001, REQ-TRS-USERTYPE-007).
        let reg = syscribe_model::user_types::UserTypeRegistry::load(model_root);
        return match reg.get_ignore_case(type_name) {
            Some(t) if prefix.is_some() => Err(format!("--prefix applies only to the Requirement template, not {}", t.name)),
            Some(t) => Ok(Some(syscribe_model::user_types::template(t, &syscribe_model::link_types::LinkTypeRegistry::load(model_root)))),
            None => Ok(None),
        };
    };
    if !type_name.eq_ignore_ascii_case("requirement") {
        if prefix.is_some() {
            return Err(format!("--prefix applies only to the Requirement template, not {type_name}"));
        }
        return Ok(Some(base.to_string()));
    }
    let configured = syscribe_model::config::load_id_prefixes(model_root)
        .remove("Requirement")
        .unwrap_or_default()
        .into_iter()
        // Malformed prefixes are ignored by the resolver (and flagged W046), so never offer one.
        .filter(|p| syscribe_model::resolver::is_valid_id_prefix(p))
        .collect::<Vec<_>>();
    let chosen = match prefix {
        Some(p) => {
            if p != "REQ" && !configured.iter().any(|c| c == p) {
                let mut valid = vec!["REQ".to_string()];
                valid.extend(configured);
                return Err(format!(
                    "unknown Requirement id prefix '{p}' (prefixes are uppercase). Valid prefixes: {}",
                    valid.join(", ")
                ));
            }
            p.to_string()
        }
        None => configured.first().cloned().unwrap_or_else(|| "REQ".to_string()),
    };
    Ok(Some(base.replacen("id: REQ-PREFIX-001", &format!("id: {chosen}-PREFIX-001"), 1)))
}

pub fn cmd_template(type_name: &str, model_root: &std::path::Path, prefix: Option<&str>) {
    if type_name.eq_ignore_ascii_case("fmeaentry") {
        eprintln!("FMEAEntry elements are synthesised from FMEASheet entries — use `template FMEASheet` instead.");
        std::process::exit(1);
    }
    let found = match template_for_model(type_name, model_root, prefix) {
        Ok(f) => f,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(1);
        }
    };
    match found {
        Some(out) => print!("{}", out),
        None => {
            let near = crate::suggest::did_you_mean(type_name, template_type_names().into_iter());
            eprintln!("Unknown type '{}'.{} Known types:", type_name, near);
            // Generated from the same inventory the templates are keyed by, so
            // the list can never omit a supported type (GH #135); the grouping
            // only orders it.
            let names = template_type_names();
            for group in TEMPLATE_GROUPS {
                let members: Vec<&str> =
                    names.iter().copied().filter(|n| template_group(n) == *group).collect();
                if members.is_empty() {
                    continue;
                }
                let label = format!("{group}:");
                let mut line = format!("  {label:<19}");
                let mut first = true;
                for n in members {
                    if !first && line.len() + n.len() + 2 > 92 {
                        eprintln!("{},", line.trim_end_matches(", "));
                        line = format!("  {:<19}", "");
                        first = true;
                    }
                    if !first {
                        line.push_str(", ");
                    }
                    line.push_str(n);
                    first = false;
                }
                eprintln!("{line}");
            }
            eprintln!("  (FMEAEntry rows are authored inside `template FMEASheet`.)");
            eprintln!("  (The local half of an imported requirement is `template Overlay`.)");
            std::process::exit(1);
        }
    }
}

/// Display groups for the unknown-type "Known types" list, in print order.
const TEMPLATE_GROUPS: &[&str] = &[
    "Native elements",
    "SysML definitions",
    "SysML usages",
    "Packages & views",
    "PLE",
    "Safety",
    "Security",
];

/// The display group of a template type. Purely presentational: a type not
/// named here falls into the SysML definition/usage group by its name, so every
/// type in [`template_type_names`] is always printed.
fn template_group(name: &str) -> &'static str {
    match name {
        "Requirement" | "TestCase" | "TestPlan" | "ADR" | "Baseline" | "PlanningItem"
        | "ReviewRecord" | "TradeStudy" | "TestEnvironment" | "ResidualRisk" | "Term" | "Glossary" => "Native elements",
        "Package" | "LibraryPackage" | "Namespace" | "Dependency" | "Diagram" | "Document" => "Packages & views",
        "FeatureDef" | "FeatureModel" | "Configuration" => "PLE",
        "HazardousEvent" | "SafetyGoal" | "FaultTree" | "FaultTreeGate" | "FaultTreeEvent"
        | "FMEASheet" | "FMEAEntry" | "ConfirmationMeasure" | "Argument" | "AssumptionOfUse"
        | "DependentFailureAnalysis" | "SafetyMechanism" => "Safety",
        "Asset" | "DamageScenario" | "ThreatScenario" | "CybersecurityGoal" | "SecurityControl"
        | "VulnerabilityReport" | "TARASheet" | "AttackTree" | "AttackTreeGate" | "AttackStep"
        | "Zone" | "Conduit" => "Security",
        n if n.ends_with("Def") => "SysML definitions",
        _ => "SysML usages",
    }
}

/// Every element type `template` has a skeleton for, in `ElementType`
/// declaration order — i.e. every authorable type except the synthesised
/// `FMEAEntry`. Drives the unknown-type error's "Known types" list.
pub fn template_type_names() -> Vec<&'static str> {
    ElementType::ALL
        .iter()
        .map(|t| t.name())
        .filter(|n| template_str(n).is_some())
        .collect()
}

/// `syscribe --help`: the command index, generated from the help registry.
pub fn print_help() {
    print!("{}", crate::help::usage_text());
}

#[cfg(test)]
mod custom_where_tests {
    use super::*;

    fn elem_with(fields: &[(&str, serde_yaml::Value)]) -> RawElement {
        let mut fm = syscribe_model::element::RawFrontmatter::default();
        for (k, v) in fields {
            fm.custom_fields.insert(k.to_string(), v.clone());
        }
        RawElement {
            qualified_name: "Test::Elem".to_string(),
            file_path: "Test/Elem.md".to_string(),
            frontmatter: fm,
            doc: String::new(),
            parse_issue: None,
            derived: std::collections::HashMap::new(),
            derive_findings: Vec::new(),
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        }
    }

    fn s(v: &str) -> serde_yaml::Value {
        serde_yaml::Value::String(v.to_string())
    }
    fn list(vs: &[&str]) -> serde_yaml::Value {
        serde_yaml::Value::Sequence(vs.iter().map(|x| s(x)).collect())
    }

    #[test]
    fn yaml_scalar_string_collapses_multiline_mapping_fallback() {
        // A non-scalar entry (e.g. a PlanningItem-shaped evidence: mapping)
        // must render as a single line -- callers embed this in a `|`-delimited
        // markdown table cell, where a raw newline breaks the row.
        let mut m = serde_yaml::Mapping::new();
        m.insert(s("ref"), s("NotAScalar"));
        m.insert(s("rationale"), s("tracked externally"));
        let rendered = yaml_scalar_string(&serde_yaml::Value::Mapping(m));
        assert!(!rendered.contains('\n'), "rendered value must not contain a raw newline: {:?}", rendered);
        assert!(rendered.contains("ref: NotAScalar"), "rendered value should still be informative: {:?}", rendered);
        assert!(rendered.contains("rationale"), "rendered value should still be informative: {:?}", rendered);
    }

    #[test]
    fn fuzzy_score_doc_cap_survives_unicode_boundary() {
        // A multi-byte char (é = 2 bytes) straddling the 2000-byte doc cap must
        // not panic when the slice boundary lands mid-character.
        let mut e = elem_with(&[]);
        // 1999 ASCII bytes, then "é" (bytes 1999..2001) so byte 2000 is mid-char.
        e.doc = "a".repeat(1999) + "ément trailing content";
        assert!(!e.doc.is_char_boundary(2000));
        // Must not panic; pattern absent → no doc-body hit.
        let _ = fuzzy_score(&e, "zzz-not-present");
        // Content before the cap is still searchable.
        assert_eq!(fuzzy_score(&e, "aaaa"), 15);
    }

    #[test]
    fn parse_precedence_longest_first() {
        // `=~` wins over `=`
        assert_eq!(
            parse_custom_where("custom.k=~pat").unwrap(),
            CustomWhere::Regex { key: "k".into(), pat: "pat".into() }
        );
        // `~=` wins over `=`
        assert_eq!(
            parse_custom_where("custom.k~=v").unwrap(),
            CustomWhere::Member { key: "k".into(), val: "v".into() }
        );
        // bare `=`
        assert_eq!(
            parse_custom_where("custom.k=v").unwrap(),
            CustomWhere::Eq { key: "k".into(), val: "v".into() }
        );
        // presence
        assert_eq!(
            parse_custom_where("custom.k").unwrap(),
            CustomWhere::Present { key: "k".into() }
        );
    }

    #[test]
    fn parse_errors_on_bad_input() {
        assert!(parse_custom_where("supplier=Bosch").is_err()); // missing custom. prefix
        assert!(parse_custom_where("custom.=v").is_err()); // empty key
        assert!(parse_custom_where("custom.").is_err()); // empty key, presence
        // Unsupported operators are errors, never folded into the key (issue #129).
        for bad in [
            "custom.k!=v", "custom.k==v", "custom.k~v", "custom.k>5", "custom.k<5",
            "custom.k>=5", "custom.k<=5", "custom.k!v",
        ] {
            let err = parse_custom_where(bad).unwrap_err();
            assert!(err.contains("unsupported --where operator"), "{bad}: {err}");
            assert!(err.contains("=~") && err.contains("~="), "{bad}: {err}");
        }
        // A supported operator's value may itself contain operator characters.
        assert_eq!(
            parse_custom_where("custom.k=a>b").unwrap(),
            CustomWhere::Eq { key: "k".into(), val: "a>b".into() }
        );
    }

    #[test]
    fn exact_scalar_and_list() {
        let e = elem_with(&[("supplier", s("Bosch")), ("nums", list(&["A-1", "A-2"]))]);
        let p = parse_custom_where("custom.supplier=Bosch").unwrap();
        assert!(custom_field_matches(&e, &p));
        let p = parse_custom_where("custom.supplier=Conti").unwrap();
        assert!(!custom_field_matches(&e, &p));
        // exact on a list: any element equals
        let p = parse_custom_where("custom.nums=A-2").unwrap();
        assert!(custom_field_matches(&e, &p));
    }

    #[test]
    fn regex_and_substring_fallback() {
        let e = elem_with(&[("cc", s("PWT-4471"))]);
        // substring via regex
        assert!(custom_field_matches(&e, &parse_custom_where("custom.cc=~PWT").unwrap()));
        // anchored regex
        assert!(custom_field_matches(&e, &parse_custom_where("custom.cc=~^PWT-\\d+$").unwrap()));
        assert!(!custom_field_matches(&e, &parse_custom_where("custom.cc=~^XXX").unwrap()));
        // invalid regex falls back to substring — literal "(" present? no, so false
        assert!(!custom_field_matches(&e, &parse_custom_where("custom.cc=~(").unwrap()));
    }

    #[test]
    fn member_list_and_scalar() {
        let e = elem_with(&[("nums", list(&["A-1001", "A-1002"])), ("one", s("solo"))]);
        assert!(custom_field_matches(&e, &parse_custom_where("custom.nums~=A-1001").unwrap()));
        assert!(!custom_field_matches(&e, &parse_custom_where("custom.nums~=A-9999").unwrap()));
        // scalar membership = equality
        assert!(custom_field_matches(&e, &parse_custom_where("custom.one~=solo").unwrap()));
    }

    #[test]
    fn presence_and_absence() {
        let e = elem_with(&[("supplier", s("Bosch"))]);
        assert!(custom_field_matches(&e, &parse_custom_where("custom.supplier").unwrap()));
        // absent field never matches, including presence
        assert!(!custom_field_matches(&e, &parse_custom_where("custom.missing").unwrap()));
        assert!(!custom_field_matches(&e, &parse_custom_where("custom.missing=x").unwrap()));
    }

    #[test]
    fn number_scalar_renders_and_matches() {
        let e = elem_with(&[("reviewCycle", serde_yaml::Value::Number(3.into()))]);
        assert!(custom_field_matches(&e, &parse_custom_where("custom.reviewCycle=3").unwrap()));
        assert_eq!(custom_field_display(&serde_yaml::Value::Number(3.into())), "3");
    }
}

// Regression for #102: PlanningItem was a fully working native type (list/types/
// validate all handled it) but template's dispatch had never been updated for it.
#[cfg(test)]
mod type_label_tests {
    //! GH #167 / REQ-TRS-CLI-011 — `list <Type>` matches every element type.
    use super::*;

    #[test]
    fn every_type_is_labelled_by_its_canonical_name() {
        for t in ElementType::ALL {
            assert_eq!(type_label(t), t.name(), "{t:?} is mislabelled");
        }
        assert_eq!(type_label(&ElementType::Unknown), "Other");
    }

    #[test]
    fn list_type_filter_matches_every_type_case_insensitively() {
        for t in ElementType::ALL {
            let name = t.name();
            assert!(type_matches(Some(t), name), "list {name} misses {t:?}");
            assert!(type_matches(Some(t), &name.to_lowercase()), "list {} misses {t:?}", name.to_lowercase());
            for other in ElementType::ALL.iter().filter(|o| *o != t) {
                assert!(!type_matches(Some(other), name), "list {name} also matches {other:?}");
            }
        }
        assert!(!type_matches(None, "Zone"));
    }
}

#[cfg(test)]
mod planning_item_template_tests {
    use super::*;

    #[test]
    fn planning_item_has_a_template() {
        let out = template_str("PlanningItem").expect("PlanningItem template");
        assert!(out.contains("type: PlanningItem"));
        assert!(out.contains("id: PI-"));
        assert!(out.contains("status:"));
    }

    #[test]
    fn planning_item_lookup_is_case_insensitive() {
        assert!(template_str("planningitem").is_some());
        assert!(template_str("PLANNINGITEM").is_some());
    }
}

#[cfg(test)]
mod every_template_tests {
    //! GH #135 / REQ-TRS-CLI-010 — every element type has a current-schema
    //! skeleton, and all of them validate together in one scratch model.
    use super::*;
    use std::path::{Path, PathBuf};
    use syscribe_model::config::ValidateConfig;
    use syscribe_model::validator::validate_with_config;
    use syscribe_model::walker::walk_model;

    /// Coverage warnings whose satisfying element is deliberately outside the
    /// skeleton set (a Requirement deriving from each goal, a cybersecurity
    /// assessment, an active TestCase, a mitigated vulnerability).
    const ALLOWED: &[&str] = &["W005", "W007", "W039", "W058", "W104", "W613", "W662", "W803", "W804", "W805"];

    fn field(out: &str, key: &str) -> Option<String> {
        let fm = out.split("---").nth(1)?;
        fm.lines().find_map(|l| {
            let v = l.strip_prefix(key)?.strip_prefix(':')?;
            let v = v.split(" #").next().unwrap_or(v).trim().trim_matches('"');
            (!v.is_empty()).then(|| v.to_string())
        })
    }

    /// Where a skeleton goes, following its own placement comments.
    fn placement(root: &Path, ty: &str, out: &str) -> PathBuf {
        let dir = match ty {
            "FaultTreeGate" | "FaultTreeEvent" => root.join("FaultTree").join("FT-PREFIX-001"),
            "AttackTreeGate" | "AttackStep" => root.join("AttackTree").join("AT-PREFIX-001"),
            _ => root.join(ty),
        };
        if matches!(ty, "Package" | "LibraryPackage" | "Namespace") {
            return dir.join("_index.md");
        }
        let stem = field(out, "id")
            .or_else(|| field(out, "name"))
            .filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or_else(|| ty.to_string());
        dir.join(format!("{stem}.md"))
    }

    #[test]
    fn every_element_type_has_a_template_except_fmea_entry() {
        let missing: Vec<&str> = ElementType::ALL
            .iter()
            .map(|t| t.name())
            .filter(|n| *n != "FMEAEntry" && template_str(n).is_none())
            .collect();
        assert!(missing.is_empty(), "no template for: {missing:?}");
        assert_eq!(template_type_names().len(), ElementType::ALL.len() - 1);
        for t in ["ReviewRecord", "ArchitectureRule", "TradeStudy", "Zone", "Conduit", "Baseline"] {
            assert!(template_type_names().contains(&t), "known types omit {t}");
        }
    }

    #[test]
    fn templates_use_the_current_schema() {
        let sd = template_str("StateDef").unwrap();
        assert!(sd.contains("isInitial: true") && sd.contains("target:") && sd.contains("source:"));
        for dep in ["\n    from:", "\n  - from:", "\n    to:", "trigger:"] {
            assert!(!sd.contains(dep), "StateDef template uses deprecated key {dep:?}");
        }
        let bl = template_str("Baseline").unwrap();
        for k in ["gitTag:", "gitCommit:", "frozenScope:", "seal:", "aggregateHash:", "elementCount:", "manifest:"] {
            assert!(bl.contains(k), "Baseline template lacks {k}");
        }
    }

    #[test]
    fn all_templates_validate_together_with_only_placeholder_findings() {
        let root = std::env::temp_dir().join(format!("syscribe-templates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for name in template_type_names() {
            let out = template_str(name).unwrap();
            let path = placement(&root, name, out);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, out).unwrap();
        }
        let elements = walk_model(&root).expect("walk scratch model");
        let cfg = ValidateConfig { model_root: Some(root.clone()), ..ValidateConfig::default() };
        let result = validate_with_config(&elements, &cfg);
        let _ = std::fs::remove_dir_all(&root);

        let unexpected: Vec<String> = result
            .findings
            .iter()
            .filter(|f| !ALLOWED.contains(&f.code))
            .filter(|f| {
                let m = f.message.to_ascii_lowercase();
                !(m.contains("does not resolve") || m.contains("unresolved"))
            })
            .map(|f| format!("{} {} {}", f.code, f.file, f.message))
            .collect();
        assert!(unexpected.is_empty(), "templates raise unexpected findings:\n{}", unexpected.join("\n"));
    }
}

/// The `lifecycle` object of a `FeatureDef` (`ADR-SYS-FEATLIFE-001`), `None` for any other element
/// and for an active feature.
fn feature_lifecycle_json(elements: &[RawElement], elem: &RawElement) -> Option<serde_json::Value> {
    if elem.frontmatter.element_type != Some(ElementType::FeatureDef) {
        return None;
    }
    let fd = elements.iter().find(|e| e.qualified_name == elem.qualified_name).unwrap_or(elem);
    syscribe_model::feature_lifecycle::lifecycle_json(elements, fd)
}
