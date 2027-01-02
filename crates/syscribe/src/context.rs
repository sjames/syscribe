//! `context <ref>` — one bounded briefing bundle for an element or PlanningItem (GH #435,
//! `REQ-TRS-CONTEXT-001`). The data function ([`build`]) and the size-bounded renderer ([`render`]) are shared
//! with the MCP `context` tool.
//!
//! The bound is on the rendered output: [`render`] drops the least important items first, one at a time, until
//! the output fits, and says what it dropped, so a caller never has to guess what a short answer left out.

use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use syscribe_model::config::ValidateConfig;
use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::resolver::Resolver;
use syscribe_model::results::ResultsData;
use syscribe_model::validator::{Finding, Severity};

pub const DEFAULT_MAX_BYTES: usize = 16_000;
pub const MIN_MAX_BYTES: usize = 1_024;
/// Neighbours listed per direction before the size bound is even applied, so a hub cannot make building slow.
const NEIGHBOUR_CAP: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Json,
}

#[derive(Debug, Clone, Default)]
pub struct Bundle {
    pub element: Value,
    pub body: String,
    pub parents: Vec<Value>,
    pub upstream: Vec<Value>,
    pub downstream: Vec<Value>,
    pub verification: Vec<Value>,
    pub planning: Vec<Value>,
    pub findings: Vec<Value>,
    /// A PlanningItem's briefing (GH #485, `REQ-TRS-HARNESS-007`): the `achieves:` requirements with their text,
    /// `breakdownAdr` and ancestry; the ancestors' text; the elements satisfying them; and the hazards. Only for a
    /// PlanningItem: for any other element these stay empty and are left out of the output.
    pub planning_item: bool,
    /// A PlanningItem's acceptance criteria with their state (GH #624, `REQ-TRS-PLANITEM-019` #context): what the
    /// item must deliver, stated first. Empty when it declares none.
    pub acceptance: Vec<Value>,
    pub requirements: Vec<Value>,
    pub ancestors: Vec<Value>,
    pub design: Vec<Value>,
    pub hazards: Vec<Value>,
    /// Why those requirements exist (GH #643, `REQ-TRS-HARNESS-008`): the safety and cybersecurity goals they (or
    /// their `derivedFrom` ancestors) come from, each followed by the hazardous events or threat scenarios behind
    /// it, then the Decision text of each `breakdownAdr`. Decisions are last, so they are the first to go.
    pub why: Vec<Value>,
    /// Requirement texts cut to fit their section's share.
    pub texts_cut: usize,
    /// Goal and decision texts of `why` cut to fit its share.
    pub why_texts_cut: usize,
    /// Section name -> items left out by the size bound.
    pub omitted: BTreeMap<&'static str, usize>,
    pub body_truncated: bool,
}

fn ident(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

fn type_name(e: &RawElement) -> &'static str {
    crate::query::type_label(e.frontmatter.element_type.as_ref().unwrap_or(&ElementType::Unknown))
}

/// One line saying what the element is: its name, else the first prose line of its body.
fn summary(e: &RawElement) -> String {
    let s = e
        .frontmatter
        .name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .or_else(|| e.doc.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("```")).map(str::to_string))
        .unwrap_or_default();
    let s: String = s.chars().take(140).collect();
    s
}

fn brief(e: &RawElement) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    m.insert("id".into(), json!(ident(e)));
    m.insert("type".into(), json!(type_name(e)));
    if let Some(s) = &e.frontmatter.status {
        m.insert("status".into(), json!(s));
    }
    m.insert("summary".into(), json!(summary(e)));
    m
}

fn with(mut m: serde_json::Map<String, Value>, k: &str, v: Value) -> Value {
    m.insert(k.into(), v);
    Value::Object(m)
}

/// Build the bundle for `key` (id or qualified name). `Err` when it names nothing.
pub fn build(elements: &[RawElement], results: Option<&ResultsData>, findings: &[Finding], config: &ValidateConfig, key: &str, depth: usize) -> Result<Bundle, String> {
    let resolver = Resolver::new(elements);
    let root = resolver
        .resolve_ref(elements, key)
        .or_else(|| resolver.get(elements, key))
        .ok_or_else(|| format!("element not found: {key}{}", crate::suggest::did_you_mean(key, elements.iter().map(|e| e.frontmatter.id.as_deref().unwrap_or(&e.qualified_name)))))?;

    // Edges once: source qname -> [(relationship, target qname)].
    let mut out_edges: HashMap<&str, Vec<(String, &RawElement)>> = HashMap::new();
    let mut in_edges: HashMap<&str, Vec<(String, &RawElement)>> = HashMap::new();
    for e in elements {
        for (rel, tgt) in crate::query::outbound_refs(e) {
            if let Some(t) = resolver.resolve_ref(elements, &tgt) {
                if std::ptr::eq(t, e) {
                    continue;
                }
                out_edges.entry(e.qualified_name.as_str()).or_default().push((rel.clone(), t));
                in_edges.entry(t.qualified_name.as_str()).or_default().push((rel, e));
            }
        }
    }

    let walk = |edges: &HashMap<&str, Vec<(String, &RawElement)>>| -> Vec<Value> {
        let mut seen: HashSet<&str> = HashSet::from([root.qualified_name.as_str()]);
        let mut queue: VecDeque<(&RawElement, usize)> = VecDeque::from([(root, 0)]);
        let mut out: Vec<Value> = Vec::new();
        while let Some((e, d)) = queue.pop_front() {
            if d >= depth {
                continue;
            }
            let mut next: Vec<&(String, &RawElement)> = edges.get(e.qualified_name.as_str()).map(|v| v.iter().collect()).unwrap_or_default();
            next.sort_by(|a, b| (ident(a.1), &a.0).cmp(&(ident(b.1), &b.0)));
            for (rel, n) in next {
                if out.len() >= NEIGHBOUR_CAP {
                    return out;
                }
                if seen.insert(n.qualified_name.as_str()) {
                    let mut b = brief(n);
                    b.insert("relationship".into(), json!(rel));
                    b.insert("depth".into(), json!(d + 1));
                    b.insert("via".into(), json!(ident(e)));
                    out.push(Value::Object(b));
                    queue.push_back((n, d + 1));
                }
            }
        }
        out
    };
    let upstream = walk(&out_edges);
    let downstream = walk(&in_edges);

    // The qualified-name ancestors, nearest first.
    let mut parents = Vec::new();
    let mut qn = root.qualified_name.as_str();
    while let Some((head, _)) = qn.rsplit_once("::") {
        if let Some(p) = resolver.get(elements, head) {
            parents.push(Value::Object(brief(p)));
        }
        qn = head;
    }

    // Verifying tests: the TestCases that hold a `verifies` link to it, with the latest verdict and rig.
    let mut verification = Vec::new();
    let mut tests: Vec<&RawElement> = in_edges.get(root.qualified_name.as_str()).into_iter().flatten().filter(|(rel, e)| rel == "verifies" && Resolver::is_native_testcase(e)).map(|(_, e)| *e).collect();
    tests.sort_by_key(|t| ident(t));
    tests.dedup_by_key(|t| ident(t));
    for tc in tests {
        let verdict = match crate::query::tc_verdict(tc, results) {
            crate::query::TcVerdict::Pass => "pass",
            crate::query::TcVerdict::Fail => "fail",
            crate::query::TcVerdict::Waived => "waived",
            crate::query::TcVerdict::Unknown => "unknown",
        };
        let mut m = brief(tc);
        m.insert("verdict".into(), json!(verdict));
        if let Some(l) = &tc.frontmatter.test_level {
            m.insert("level".into(), json!(format!("{l:?}")));
        }
        let id = syscribe_model::result_join::canonical(tc);
        if let Some(r) = results.and_then(|r| r.records_for(&id).max_by_key(|r| crate::envmatrix::record_time(r).unwrap_or(i64::MIN))) {
            if let Some(p) = &r.provenance {
                if let Some(env) = &p.environment {
                    m.insert("environment".into(), json!(env));
                }
                if let Some(c) = p.build.as_ref().and_then(|b| b.commit.as_ref()) {
                    m.insert("build".into(), json!(c));
                }
                if let Some(t) = p.finished_at.as_ref().or(p.started_at.as_ref()) {
                    m.insert("at".into(), json!(t));
                }
            }
        }
        verification.push(Value::Object(m));
    }

    // PlanningItem: tree position, what it achieves, proof, claim and unresolved items.
    let mut planning = Vec::new();
    if root.frontmatter.element_type == Some(ElementType::PlanningItem) {
        let f = &root.frontmatter;
        // GH #622 (REQ-TRS-PLANITEM-014): own and effective priority, and what raised it.
        let p = syscribe_model::priority::compute_with(elements, &resolver).of(root);
        let mut text = format!("effective {} (own {}", p.effective.name(), p.own.map(|l| l.name()).unwrap_or("not set, medium"));
        if let (Some(by), Some(via)) = (&p.raised_by, &p.raised_via) {
            text.push_str(&format!("; raised by {by} via {}", via.join(", ")));
        }
        text.push(')');
        let mut prio = json!({"role": "priority", "text": text});
        for (k, v) in p.json_fields() {
            prio[k] = v;
        }
        planning.push(prio);
        if let Some(p) = f.parent.as_deref().and_then(|p| resolver.resolve_ref(elements, p)) {
            planning.push(with(brief(p), "role", json!("parent")));
        }
        let mut kids: Vec<&RawElement> = elements
            .iter()
            .filter(|e| e.frontmatter.element_type == Some(ElementType::PlanningItem) && e.frontmatter.parent.as_deref().and_then(|p| resolver.resolve_ref(elements, p)).is_some_and(|p| std::ptr::eq(p, root)))
            .collect();
        kids.sort_by_key(|k| ident(k));
        for k in kids {
            planning.push(with(brief(k), "role", json!("child")));
        }
        for a in f.achieves.iter().flatten() {
            let b = resolver.resolve_ref(elements, a).map(|e| brief(e)).unwrap_or_else(|| serde_json::Map::from_iter([("id".to_string(), json!(a))]));
            planning.push(with(b, "role", json!("achieves")));
        }
        // A `commit:` entry carries the resolved full sha and subject line (GH #455).
        let dir = std::path::Path::new(&root.file_path).parent().map(|d| if d.as_os_str().is_empty() { std::path::Path::new(".") } else { d });
        // An entry's `repo:` names the repository holding its commit (GH #588).
        let base = syscribe_model::commit_evidence::repo_base(config);
        let commits = syscribe_model::commit_evidence::CommitCheck::with_base(dir, base.as_deref(), f.evidence.iter().flatten());
        for ev in f.evidence.iter().flatten() {
            let mut item = json!({"role": "evidence", "entry": serde_yaml_to_json(ev)});
            if let Some(c) = syscribe_model::commit_evidence::describe_entry(&commits, ev) {
                item["commit"] = c;
            }
            planning.push(item);
        }
        for b in f.blocked_by.iter().flatten() {
            planning.push(json!({"role": "blockedBy", "id": b}));
        }
        if let Some(c) = &f.claimed_by {
            planning.push(json!({"role": "claim", "by": c, "at": f.claimed_at}));
        }
        if let Some(a) = &f.assigned_to {
            planning.push(json!({"role": "assignedTo", "id": a}));
        }
        for q in syscribe_model::questions::parse(root).0.iter().filter(|q| q.status == "open") {
            planning.push(json!({"role": "openQuestion", "id": q.reference(), "text": q.text}));
        }
    }

    let is_pi = root.frontmatter.element_type == Some(ElementType::PlanningItem);
    let (requirements, ancestors, design, hazards, why) = if is_pi { planning_brief(elements, &resolver, config, root) } else { Default::default() };
    let acceptance: Vec<Value> = if is_pi {
        syscribe_model::acceptance::evaluate_with_config(root, elements, &resolver, config).iter().map(|x| x.to_json()).collect()
    } else {
        Vec::new()
    };

    // Findings on the element and on its listed neighbours, errors first.
    let mut files: HashMap<&str, String> = HashMap::new();
    files.insert(root.file_path.as_str(), ident(root));
    for v in upstream.iter().chain(&downstream).chain(&verification) {
        if let Some(id) = v["id"].as_str() {
            if let Some(e) = resolver.resolve_ref(elements, id) {
                files.entry(e.file_path.as_str()).or_insert_with(|| ident(e));
            }
        }
    }
    let mut fs: Vec<Value> = findings
        .iter()
        .filter_map(|f| {
            let who = files.get(f.file.as_str())?;
            let sev = if matches!(f.severity, Severity::Error) { "error" } else { "warning" };
            Some(json!({"code": f.code, "severity": sev, "element": who, "message": f.message}))
        })
        .collect();
    fs.sort_by_key(|v| (v["severity"] != "error", v["element"].as_str().map(|s| s != ident(root)).unwrap_or(true)));

    let mut el = brief(root);
    el.insert("qualifiedName".into(), json!(root.qualified_name));
    el.insert("file".into(), json!(root.file_path));
    if let Some(n) = &root.frontmatter.name {
        el.insert("name".into(), json!(n));
    }
    Ok(Bundle {
        element: Value::Object(el),
        body: root.doc.trim().to_string(),
        parents,
        upstream,
        downstream,
        verification,
        planning,
        findings: fs,
        planning_item: is_pi,
        acceptance,
        requirements,
        ancestors,
        design,
        hazards,
        why,
        ..Default::default()
    })
}

fn named(e: &RawElement) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    m.insert("id".into(), json!(ident(e)));
    if let Some(n) = &e.frontmatter.name {
        m.insert("name".into(), json!(n));
    }
    if let Some(s) = &e.frontmatter.status {
        m.insert("status".into(), json!(s));
    }
    m
}

/// Ancestors are followed this far up `derivedFrom`, so a cycle or a very deep tree cannot make the brief slow.
const ANCESTOR_CAP: usize = 32;

type PlanningBrief = (Vec<Value>, Vec<Value>, Vec<Value>, Vec<Value>, Vec<Value>);

/// The first line of an element's body that is prose (not blank, not a heading), for a one-line entry.
fn first_line(e: &RawElement) -> &str {
    e.doc.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("")
}

/// The text under an ADR's `Decision` heading (any level, up to the next heading of that level or higher), or the
/// whole body when it has no such heading. Headings inside a code fence are not headings.
fn decision_text(doc: &str) -> String {
    let level = |l: &str| {
        let t = l.trim_start();
        let n = t.bytes().take_while(|b| *b == b'#').count();
        (n > 0 && n <= 6 && t[n..].starts_with(' ')).then_some(n)
    };
    let (mut fenced, mut found, mut out) = (false, None::<usize>, Vec::new());
    for l in doc.lines() {
        if l.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        match (found, if fenced { None } else { level(l) }) {
            (None, Some(n)) if l.trim_start()[n..].trim().to_ascii_lowercase().starts_with("decision") => found = Some(n),
            (Some(at), Some(n)) if n <= at => break,
            (Some(_), _) => out.push(l),
            _ => {}
        }
    }
    if found.is_none() {
        return doc.trim().to_string();
    }
    out.join("\n").trim().to_string()
}

/// The goals, hazards and decisions behind `reqs` (GH #643). `chains[i]` are the `derivedFrom` ancestors of
/// `reqs[i]`, nearest first: a goal an ancestor names is why the achieved requirement exists too.
fn why_brief(elements: &[RawElement], resolver: &Resolver, reqs: &[&RawElement], chains: &[Vec<&RawElement>]) -> Vec<Value> {
    // Goals in first-met order, each with the achieved requirements it explains and the requirement naming it.
    let mut goals: Vec<(&RawElement, Vec<String>, Option<String>)> = Vec::new();
    for (r, chain) in reqs.iter().zip(chains) {
        for holder in std::iter::once(*r).chain(chain.iter().copied()) {
            let fm = &holder.frontmatter;
            for g in fm.derived_from_safety_goal.iter().chain(fm.derived_from_cybersecurity_goal.iter().flatten()) {
                let Some(ge) = resolver.resolve_ref(elements, g) else { continue };
                let of = ident(r);
                match goals.iter_mut().find(|(x, ..)| std::ptr::eq(*x, ge)) {
                    Some((_, ofs, _)) if !ofs.contains(&of) => ofs.push(of),
                    Some(_) => {}
                    None => goals.push((ge, vec![of], (!std::ptr::eq(holder, *r)).then(|| ident(holder)))),
                }
            }
        }
    }
    let mut why = Vec::new();
    for (g, of, via) in goals {
        let fm = &g.frontmatter;
        let security = fm.element_type.as_ref() == Some(&ElementType::CybersecurityGoal);
        let mut m = named(g);
        m.insert("role".into(), json!(if security { "cybersecurityGoal" } else { "safetyGoal" }));
        m.insert("of".into(), json!(of));
        if let Some(v) = via {
            m.insert("via".into(), json!(v));
        }
        let level = fm.asil_level.as_ref().map(|a| if a.to_ascii_uppercase().starts_with("ASIL") || a == "QM" { a.clone() } else { format!("ASIL {a}") })
            .or_else(|| fm.sil_level.map(|s| format!("SIL {s}")))
            .or_else(|| fm.pl_level.as_ref().map(|p| format!("PL {p}")))
            .or_else(|| fm.cal_level.clone());
        if let Some(l) = level {
            m.insert("level".into(), json!(l));
        }
        for (k, v) in [("safeState", &fm.safe_state), ("ftti", &fm.ftti)] {
            if let Some(v) = v.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                m.insert(k.into(), json!(v));
            }
        }
        m.insert("text".into(), json!(g.doc.trim()));
        let goal_id = ident(g);
        why.push(Value::Object(m));
        // The hazardous events or threat scenarios behind it, one line each.
        let (role, refs) = if security { ("threatScenario", &fm.threat_scenarios) } else { ("hazardousEvent", &fm.hazardous_events) };
        for r in refs.iter().flatten() {
            let Some(e) = resolver.resolve_ref(elements, r) else {
                why.push(json!({"id": r, "role": role, "of": goal_id, "unresolved": true}));
                continue;
            };
            let f = &e.frontmatter;
            let mut m = named(e);
            m.insert("role".into(), json!(role));
            m.insert("of".into(), json!(goal_id));
            let rating: Vec<&str> = [&f.severity, &f.exposure, &f.controllability, &f.attack_feasibility, &f.attack_vector].into_iter().filter_map(|x| x.as_deref()).collect();
            if !rating.is_empty() {
                m.insert("rating".into(), json!(rating.join(" ")));
            }
            let line = [f.operational_situation.as_deref().unwrap_or("").trim(), first_line(e)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" — ");
            if !line.is_empty() {
                m.insert("summary".into(), json!(line));
            }
            why.push(Value::Object(m));
        }
    }
    // The decisions, last: the Decision section of each `breakdownAdr`, once per ADR.
    let mut decisions: Vec<(&RawElement, Vec<String>)> = Vec::new();
    for r in reqs {
        let Some(adr) = r.frontmatter.breakdown_adr.as_deref().and_then(|a| resolver.resolve_ref(elements, a)) else { continue };
        match decisions.iter_mut().find(|(x, _)| std::ptr::eq(*x, adr)) {
            Some((_, ofs)) => ofs.push(ident(r)),
            None => decisions.push((adr, vec![ident(r)])),
        }
    }
    for (adr, of) in decisions {
        let text = decision_text(&adr.doc);
        if text.is_empty() {
            continue;
        }
        let mut m = named(adr);
        m.insert("role".into(), json!("decision"));
        m.insert("of".into(), json!(of));
        m.insert("text".into(), json!(text));
        why.push(Value::Object(m));
    }
    why
}

/// What an agent needs before starting a PlanningItem (GH #485, `ADR-SYS-HARNESS-001` decision 6): the requirements
/// it achieves with their text, decision and ancestry; the ancestors' text; the elements that satisfy those
/// requirements with their `implementedBy:` paths; and the hazards — suspect links touching any of them, protected
/// paths among those files, and the claim lease.
fn planning_brief(elements: &[RawElement], resolver: &Resolver, config: &ValidateConfig, root: &RawElement) -> PlanningBrief {
    let (mut requirements, mut ancestors, mut design, mut hazards) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut reqs: Vec<&RawElement> = Vec::new();
    for a in root.frontmatter.achieves.iter().flatten() {
        match resolver.resolve_ref(elements, a) {
            Some(r) if !reqs.iter().any(|x| std::ptr::eq(*x, r)) => reqs.push(r),
            Some(_) => {}
            None => requirements.push(json!({"id": a, "role": "achieves", "unresolved": true})),
        }
    }
    let mut seen_ancestor: HashSet<&str> = HashSet::new();
    let mut chains: Vec<Vec<&RawElement>> = Vec::new();
    for r in &reqs {
        let mut item = named(r);
        item.insert("role".into(), json!("achieves"));
        item.insert("text".into(), json!(r.doc.trim()));
        if let Some(adr) = r.frontmatter.breakdown_adr.as_deref() {
            item.insert("breakdownAdr".into(), resolver.resolve_ref(elements, adr).map(|e| Value::Object(named(e))).unwrap_or_else(|| json!({"id": adr, "unresolved": true})));
        }
        // `derivedFrom` ancestors, breadth first: nearest first.
        let mut chain: Vec<&RawElement> = Vec::new();
        let mut queue: VecDeque<&RawElement> = VecDeque::from([*r]);
        while let Some(e) = queue.pop_front() {
            for p in e.frontmatter.derived_from.iter().flatten() {
                if let Some(pe) = resolver.resolve_ref(elements, p) {
                    if chain.len() < ANCESTOR_CAP && !std::ptr::eq(pe, *r) && !chain.iter().any(|c| std::ptr::eq(*c, pe)) {
                        chain.push(pe);
                        queue.push_back(pe);
                    }
                }
            }
        }
        item.insert("ancestors".into(), json!(chain.iter().map(|a| Value::Object(named(a))).collect::<Vec<_>>()));
        requirements.push(Value::Object(item));
        chains.push(chain.clone());
        for a in chain {
            if seen_ancestor.insert(a.qualified_name.as_str()) {
                let mut m = named(a);
                m.insert("role".into(), json!("ancestor"));
                m.insert("of".into(), json!(ident(r)));
                m.insert("text".into(), json!(a.doc.trim()));
                ancestors.push(Value::Object(m));
            }
        }
    }

    // The elements that `satisfies:` one of those requirements.
    let mut touched: HashSet<&str> = HashSet::from([root.qualified_name.as_str()]);
    touched.extend(reqs.iter().map(|r| r.qualified_name.as_str()));
    let mut satisfiers: Vec<&RawElement> = Vec::new();
    for e in elements {
        let sat: Vec<String> = e.frontmatter.satisfies.iter().flatten().filter_map(|s| resolver.resolve_ref(elements, s)).filter(|t| reqs.iter().any(|r| std::ptr::eq(*r, *t))).map(ident).collect();
        if sat.is_empty() {
            continue;
        }
        let mut m = brief(e);
        m.insert("role".into(), json!("satisfies"));
        m.insert("satisfies".into(), json!(sat));
        m.insert("implementedBy".into(), json!(e.frontmatter.implemented_by.clone().unwrap_or_default()));
        design.push(Value::Object(m));
        touched.insert(e.qualified_name.as_str());
        satisfiers.push(e);
    }

    // Hazards, most pressing first (the last are dropped first under the bound). The claim lease ([agents] claim_ttl).
    if root.frontmatter.claimed_by.as_deref().is_some_and(|c| !c.trim().is_empty()) {
        let ttl = config.model_root.as_deref().map(syscribe_model::claim_lease::ttl_config).unwrap_or(syscribe_model::claim_lease::DEFAULT_CLAIM_TTL_SECS);
        let now = syscribe_model::claim_lease::now();
        if let Some(c) = syscribe_model::claim_lease::claim(root, ttl, now) {
            let at = root.frontmatter.claimed_at.as_deref().map(str::trim).filter(|s| !s.is_empty());
            let expires = at.and_then(syscribe_model::reserved_ids::parse_rfc3339).map(|t| syscribe_model::reserved_ids::format_rfc3339(t.saturating_add(ttl)));
            let state = match (&c, &expires) {
                (_, None) => "undated",
                (syscribe_model::claim_lease::Claim::Expired { .. }, _) => "expired",
                _ => "live",
            };
            let message = match state {
                "expired" => format!("the claim by {} expired at {}: `claim` takes it over", c.by(), expires.as_deref().unwrap_or("")),
                "live" => format!("claimed by {} until {}: re-run `claim` to keep a longer task", c.by(), expires.as_deref().unwrap_or("")),
                _ => format!("claimed by {} with no readable `claimedAt`: the claim never expires", c.by()),
            };
            let mut h = json!({"role": "claimLease", "by": c.by(), "at": at, "state": state, "ttl": syscribe_model::claim_lease::format_ttl(ttl), "message": message});
            if let Some(x) = expires {
                h["expiresAt"] = json!(x);
            }
            hazards.push(h);
        }
    }
    // `implementedBy:` paths an agent may not write ([agents] protected_paths, judged as `guard` judges them).
    if let Some(guard) = config.model_root.as_deref().and_then(|m| crate::guard::Guard::load(m).ok()) {
        for e in &satisfiers {
            for entry in e.frontmatter.implemented_by.iter().flatten() {
                let path = syscribe_model::code_symbols::path_part(entry);
                let syscribe_model::config::SourceLocation::Local(abs) = config.classify_source(path) else { continue };
                if let crate::guard::Verdict::Refused { pattern, .. } = guard.check(&abs) {
                    hazards.push(json!({
                        "role": "protectedPath",
                        "path": entry,
                        "element": ident(e),
                        "pattern": pattern,
                        "message": format!("[agents] protected_paths protects it (`{pattern}`): an agent may not edit it; leave the change to a person"),
                    }));
                }
            }
        }
    }
    // Suspect links (W090) whose source or target is any of those elements.
    for l in syscribe_model::suspect::scan(elements, resolver).into_iter().filter(|l| l.state == syscribe_model::suspect::LinkState::Suspect) {
        let target = resolver.resolve_ref(elements, &l.target_ref);
        if touched.contains(l.source_qname.as_str()) || target.is_some_and(|t| touched.contains(t.qualified_name.as_str())) {
            let tgt = target.map(ident).unwrap_or_else(|| l.target_ref.clone());
            hazards.push(json!({
                "role": "suspectLink",
                "source": l.source_label(),
                "target": tgt,
                "link": l.kind,
                "message": format!("{} changed since {} last reviewed its `{}` link: re-check it, then `suspect accept {} {}`", tgt, l.source_label(), l.kind, l.source_label(), l.target_ref),
            }));
        }
    }
    let why = why_brief(elements, resolver, &reqs, &chains);
    (requirements, ancestors, design, hazards, why)
}

fn serde_yaml_to_json(v: &serde_yaml::Value) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

// ── rendering with a bound ───────────────────────────────────────────────────

fn line(v: &Value) -> String {
    let g = |k: &str| v[k].as_str().unwrap_or("");
    // The bold lead is the first of these the row has (GH #648: a finding has a code, no id or role); a row with
    // none of them starts with its first plain field.
    let head = ["id", "role", "code"].into_iter().find(|k| !g(k).is_empty());
    let mut s = match head {
        Some(k) => format!("- **{}**", g(k)),
        None => "-".to_string(),
    };
    for k in ["role", "relationship", "type", "status", "verdict", "severity", "code"] {
        if !g(k).is_empty() && Some(k) != head {
            s.push_str(&format!(" · {}", g(k)));
        }
    }
    for k in ["environment", "build", "at", "by", "element"] {
        if !g(k).is_empty() {
            s.push_str(&format!(" · {k} {}", &g(k)[..g(k).len().min(40)]));
        }
    }
    for k in ["summary", "message", "text"] {
        if !g(k).is_empty() {
            s.push_str(&format!(" — {}", g(k)));
            break;
        }
    }
    if let Some(d) = v["depth"].as_u64().filter(|d| *d > 1) {
        s.push_str(&format!(" (depth {d} via {})", g("via")));
    }
    let list = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default();
    if !list("satisfies").is_empty() {
        s.push_str(&format!(" · satisfies {}", list("satisfies").join(", ")));
    }
    if !list("implementedBy").is_empty() {
        s.push_str(&format!(" · implementedBy {}", list("implementedBy").iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(", ")));
    }
    if v.get("entry").is_some() {
        s.push_str(&format!(" {}", v["entry"]));
    }
    if let Some(c) = v.get("commit") {
        let repo = c["repo"].as_str().map(|r| format!(" in repo {r}")).unwrap_or_default();
        match (c["sha"].as_str(), c["subject"].as_str()) {
            (Some(sha), Some(subject)) => s.push_str(&format!(" → {sha}{repo} \"{subject}\"")),
            _ => s.push_str(&format!(" ({}{repo})", c["status"].as_str().unwrap_or(""))),
        }
    }
    s
}

fn section(out: &mut String, title: &str, items: &[Value], omitted: usize) {
    if items.is_empty() && omitted == 0 {
        return;
    }
    out.push_str(&format!("\n## {title}\n\n"));
    for i in items {
        out.push_str(&line(i));
        out.push('\n');
    }
    if omitted > 0 {
        out.push_str(&format!("- _… {omitted} more omitted_\n"));
    }
}

/// The acceptance criteria (GH #624): `- **A1** · met — text (evidence: …)`, a waived one with its rationale, an
/// unmet one with why.
fn acceptance_section(out: &mut String, items: &[Value], omitted: usize) {
    if items.is_empty() && omitted == 0 {
        return;
    }
    out.push_str("\n## Acceptance (what this item must deliver)\n\n");
    for v in items {
        let g = |k: &str| v[k].as_str().unwrap_or("");
        let mut l = format!("- **{}** · {} — {}", g("id"), g("state"), g("text"));
        if let Some(w) = v["waived"].as_array() {
            l.push_str(&format!(" · waived: {}", w.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; ")));
        }
        if !g("why").is_empty() {
            l.push_str(&format!(" · {}", g("why")));
        }
        if let Some(ev) = v["evidence"].as_array().filter(|a| !a.is_empty()) {
            l.push_str(&format!(" (evidence: {})", ev.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")));
        }
        out.push_str(&l);
        out.push('\n');
    }
    if omitted > 0 {
        out.push_str(&format!("- _… {omitted} more omitted_\n"));
    }
}

/// Requirements with their full text: a heading per requirement, its decision and ancestry, then the text.
fn requirement_section(out: &mut String, title: &str, items: &[Value], omitted: usize) {
    if items.is_empty() && omitted == 0 {
        return;
    }
    out.push_str(&format!("\n## {title}\n"));
    let label = |v: &Value| match v["name"].as_str() {
        Some(n) => format!("{} ({n})", v["id"].as_str().unwrap_or("")),
        None => v["id"].as_str().unwrap_or("").to_string(),
    };
    for v in items {
        let g = |k: &str| v[k].as_str().unwrap_or("");
        out.push_str(&format!("\n### {}{}{}", g("id"), if g("name").is_empty() { String::new() } else { format!(" — {}", g("name")) }, if g("status").is_empty() { String::new() } else { format!(" · {}", g("status")) }));
        if !g("of").is_empty() {
            out.push_str(&format!(" (ancestor of {})", g("of")));
        }
        if v["unresolved"] == true {
            out.push_str(" (does not resolve)");
        }
        out.push('\n');
        let mut meta: Vec<String> = Vec::new();
        if let Some(a) = v.get("breakdownAdr") {
            meta.push(format!("broken down by {}{}", label(a), a["status"].as_str().map(|s| format!(", {s}")).unwrap_or_default()));
        }
        if let Some(anc) = v["ancestors"].as_array().filter(|a| !a.is_empty()) {
            meta.push(format!("derived from {}", anc.iter().map(label).collect::<Vec<_>>().join(" ← ")));
        }
        if !meta.is_empty() {
            out.push_str(&format!("\n{}\n", meta.join(" · ")));
        }
        if !g("text").is_empty() {
            out.push_str(&format!("\n{}{}\n", g("text"), if v["textTruncated"] == true { " …" } else { "" }));
        }
    }
    if omitted > 0 {
        out.push_str(&format!("\n_… {omitted} more omitted_\n"));
    }
}

/// Why (GH #643): a heading and the text for a goal or a decision, one line for a hazardous event or threat.
fn why_section(out: &mut String, items: &[Value], omitted: usize) {
    if items.is_empty() && omitted == 0 {
        return;
    }
    out.push_str("\n## Why (the goals, hazards and decisions behind those requirements)\n");
    let list = |v: &Value| v.as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let mut in_list = false;
    for v in items {
        let g = |k: &str| v[k].as_str().unwrap_or("");
        let name = if g("name").is_empty() { String::new() } else { format!(" — {}", g("name")) };
        match g("role") {
            role @ ("hazardousEvent" | "threatScenario") => {
                if !in_list {
                    out.push('\n');
                }
                in_list = true;
                let mut l = format!("- {} **{}**{name}", if role == "hazardousEvent" { "hazardous event" } else { "threat" }, g("id"));
                if v["unresolved"] == true {
                    l.push_str(" (does not resolve)");
                }
                for k in ["rating", "status"] {
                    if !g(k).is_empty() {
                        l.push_str(&format!(" · {}", g(k)));
                    }
                }
                if !g("summary").is_empty() {
                    l.push_str(&format!(" — {}", g("summary")));
                }
                out.push_str(&l);
                out.push('\n');
            }
            role => {
                in_list = false;
                let kind = match role {
                    "safetyGoal" => "safety goal",
                    "cybersecurityGoal" => "cybersecurity goal",
                    _ => "decision",
                };
                let mut h = format!("\n### {}{name} · {kind}", g("id"));
                for k in ["level", "status"] {
                    if !g(k).is_empty() {
                        h.push_str(&format!(" · {}", g(k)));
                    }
                }
                let of = list(&v["of"]);
                h.push_str(&match (role, g("via")) {
                    ("decision", _) => format!(" (breaks down {of})"),
                    (_, "") => format!(" (behind {of})"),
                    (_, via) => format!(" (behind {of}, through {via})"),
                });
                out.push_str(&h);
                out.push('\n');
                let meta: Vec<String> = [("safe state", "safeState"), ("FTTI", "ftti")].into_iter().filter(|(_, k)| !g(k).is_empty()).map(|(l, k)| format!("{l}: {}", g(k))).collect();
                if !meta.is_empty() {
                    out.push_str(&format!("\n{}\n", meta.join(" · ")));
                }
                if !g("text").is_empty() {
                    out.push_str(&format!("\n{}{}\n", g("text"), if v["textTruncated"] == true { " …" } else { "" }));
                }
            }
        }
    }
    if omitted > 0 {
        out.push_str(&format!("\n_… {omitted} more omitted_\n"));
    }
}

/// Each PlanningItem section's share of the bound (`REQ-TRS-HARNESS-007`), so a long requirement text cannot crowd
/// out the design and the hazards.
const SHARES: &[(&str, usize)] = &[("requirements", 30), ("ancestors", 8), ("design", 12), ("hazards", 10), ("why", 15)];

fn item_size(v: &Value) -> usize {
    serde_json::to_string(v).map(|t| t.len()).unwrap_or(0) + 8
}

fn cut_at(s: &str, max: usize) -> &str {
    let mut cut = max.min(s.len());
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    &s[..cut]
}

/// Hold each PlanningItem section to its share of `max`: requirement texts are cut first (marked `textTruncated`),
/// then items are dropped from the end, and the notice counts them.
fn apply_shares(b: &mut Bundle, max: usize) {
    for (name, pct) in SHARES {
        let budget = max * pct / 100;
        let list = match *name {
            "requirements" => &mut b.requirements,
            "ancestors" => &mut b.ancestors,
            "design" => &mut b.design,
            "why" => &mut b.why,
            _ => &mut b.hazards,
        };
        // `why`: the decisions are there "when they fit", so their text gives way first, to what the goals and the
        // hazards leave of the share; only then are all texts held to an equal share.
        let mut shares: Vec<usize> = vec![budget / list.len().max(1); list.len()];
        if *name == "why" {
            let is_decision = |v: &Value| v["role"] == "decision";
            let others: usize = list.iter().filter(|v| !is_decision(v)).map(item_size).sum();
            let n = list.iter().filter(|v| is_decision(v)).count().max(1);
            let room = budget.saturating_sub(others) / n;
            let fits = list.iter().map(|v| if is_decision(v) { item_size(v).min(room) } else { item_size(v) }).sum::<usize>() <= budget;
            if fits {
                shares = list.iter().map(|v| if is_decision(v) { room } else { usize::MAX }).collect();
            }
        }
        if matches!(*name, "requirements" | "why") && !list.is_empty() {
            for (v, share) in list.iter_mut().zip(shares) {
                let size = item_size(v);
                if size <= share {
                    continue;
                }
                let text = v["text"].as_str().unwrap_or("").to_string();
                // Room for the `textTruncated` marker the cut adds.
                let keep = text.len().saturating_sub(size - share + r#","textTruncated":true"#.len());
                if keep < text.len() {
                    v["text"] = json!(cut_at(&text, keep));
                    v["textTruncated"] = json!(true);
                    if *name == "why" {
                        b.why_texts_cut += 1;
                    } else {
                        b.texts_cut += 1;
                    }
                }
            }
        }
        let mut dropped = 0;
        while !list.is_empty() && list.iter().map(item_size).sum::<usize>() > budget {
            list.pop();
            dropped += 1;
        }
        if dropped > 0 {
            *b.omitted.entry(*name).or_insert(0) += dropped;
        }
    }
}

fn om(b: &Bundle, k: &'static str) -> usize {
    b.omitted.get(k).copied().unwrap_or(0)
}

fn notice(b: &Bundle, max: usize) -> Option<Value> {
    if b.omitted.is_empty() && !b.body_truncated && b.texts_cut == 0 && b.why_texts_cut == 0 {
        return None;
    }
    let mut parts: Vec<String> = b.omitted.iter().map(|(k, n)| format!("{n} {k}")).collect();
    if b.body_truncated {
        parts.push("the end of the body".to_string());
    }
    if b.texts_cut > 0 {
        parts.push(format!("the end of {} requirement text(s)", b.texts_cut));
    }
    if b.why_texts_cut > 0 {
        parts.push(format!("the end of {} goal or decision text(s)", b.why_texts_cut));
    }
    let mut v = json!({"maxBytes": max, "omitted": b.omitted, "bodyTruncated": b.body_truncated, "message": format!("Truncated to fit {max} bytes; omitted: {}. Raise --max-bytes or lower --depth.", parts.join(", "))});
    if b.texts_cut > 0 {
        v["requirementTextsCut"] = json!(b.texts_cut);
    }
    if b.why_texts_cut > 0 {
        v["whyTextsCut"] = json!(b.why_texts_cut);
    }
    Some(v)
}

fn render_once(b: &Bundle, fmt: Format, max: usize) -> String {
    let note = notice(b, max);
    match fmt {
        Format::Json => {
            let mut v = json!({
                "schemaVersion": "1.0",
                "element": b.element,
                "body": b.body,
                "parents": b.parents,
                "upstream": b.upstream,
                "downstream": b.downstream,
                "verification": b.verification,
                "planning": b.planning,
                "findings": b.findings,
            });
            if b.planning_item {
                if !b.acceptance.is_empty() || om(b, "acceptance") > 0 {
                    v["acceptance"] = json!(b.acceptance);
                }
                v["requirements"] = json!(b.requirements);
                v["ancestors"] = json!(b.ancestors);
                v["design"] = json!(b.design);
                v["hazards"] = json!(b.hazards);
                if !b.why.is_empty() || om(b, "why") > 0 {
                    v["why"] = json!(b.why);
                }
            }
            if let Some(n) = note {
                v["truncated"] = n;
            }
            serde_json::to_string_pretty(&v).unwrap()
        }
        Format::Markdown => {
            let e = &b.element;
            let mut s = format!("# {} — {}\n\n{} · {}", e["id"].as_str().unwrap_or(""), e["summary"].as_str().unwrap_or(""), e["type"].as_str().unwrap_or(""), e["status"].as_str().unwrap_or("no status"));
            s.push_str(&format!(" · `{}`\n", e["file"].as_str().unwrap_or("")));
            if !b.body.is_empty() {
                s.push_str(&format!("\n{}{}\n", b.body, if b.body_truncated { " …" } else { "" }));
            }
            acceptance_section(&mut s, &b.acceptance, om(b, "acceptance"));
            section(&mut s, "Planning", &b.planning, om(b, "planning"));
            if b.planning_item {
                requirement_section(&mut s, "Requirements (achieves)", &b.requirements, om(b, "requirements"));
                why_section(&mut s, &b.why, om(b, "why"));
                section(&mut s, "Design (satisfies those requirements)", &b.design, om(b, "design"));
                section(&mut s, "Hazards", &b.hazards, om(b, "hazards"));
                requirement_section(&mut s, "Ancestor requirements", &b.ancestors, om(b, "ancestors"));
            }
            section(&mut s, "Verification", &b.verification, om(b, "verification"));
            section(&mut s, "Upstream (this links to)", &b.upstream, om(b, "upstream"));
            section(&mut s, "Downstream (links to this)", &b.downstream, om(b, "downstream"));
            section(&mut s, "Findings", &b.findings, om(b, "findings"));
            section(&mut s, "Parents", &b.parents, om(b, "parents"));
            if let Some(n) = note {
                s.push_str(&format!("\n> **Truncated.** {}\n", n["message"].as_str().unwrap_or("")));
            }
            s
        }
    }
}

/// Render within `max` bytes, dropping the least important items first and saying what was dropped.
/// Order of loss: downstream, upstream, parents, findings, then (for a PlanningItem) ancestors and design,
/// verification, (why, hazards, requirements), planning and finally the body —
/// the things that say what the element *is* and how it is verified go last.
pub fn render(mut b: Bundle, fmt: Format, max: usize) -> String {
    // A long body must not crowd out the links and verification state: it is held to a third of the bound first.
    let body_cap = max / 3;
    if b.body.len() > body_cap {
        let mut cut = body_cap;
        while !b.body.is_char_boundary(cut) {
            cut -= 1;
        }
        b.body.truncate(cut);
        b.body_truncated = true;
    }
    if b.planning_item {
        apply_shares(&mut b, max);
    }
    loop {
        let s = render_once(&b, fmt, max);
        if s.len() <= max {
            return s;
        }
        // Drop in chunks when far over, to keep large hubs quick.
        let over = s.len() - max;
        let chunk = (over / 400).max(1);
        macro_rules! shed {
            ($field:ident, $name:expr) => {
                if !b.$field.is_empty() {
                    let n = chunk.min(b.$field.len());
                    let keep = b.$field.len() - n;
                    b.$field.truncate(keep);
                    *b.omitted.entry($name).or_insert(0) += n;
                    continue;
                }
            };
        }
        shed!(downstream, "downstream");
        shed!(upstream, "upstream");
        shed!(parents, "parents");
        shed!(findings, "findings");
        shed!(ancestors, "ancestors");
        shed!(design, "design");
        shed!(verification, "verification");
        shed!(why, "why");
        shed!(hazards, "hazards");
        shed!(requirements, "requirements");
        shed!(planning, "planning");
        shed!(acceptance, "acceptance");
        if !b.body.is_empty() {
            let mut cut = b.body.len().saturating_sub(over.max(64)).min(b.body.len() / 2 * 2);
            while !b.body.is_char_boundary(cut) {
                cut -= 1;
            }
            b.body.truncate(cut);
            b.body_truncated = true;
            continue;
        }
        // Nothing left to drop: the header alone does not fit.
        return match fmt {
            Format::Json => json!({"schemaVersion": "1.0", "element": {"id": b.element["id"]}, "truncated": {"maxBytes": max, "message": "max-bytes is too small for even the element header"}}).to_string(),
            Format::Markdown => {
                let mut t = s;
                let mut cut = max;
                while !t.is_char_boundary(cut) {
                    cut -= 1;
                }
                t.truncate(cut);
                t
            }
        };
    }
}

pub const USAGE: &str = "Usage: syscribe -m <root> context <ref> [--depth N] [--max-bytes N] [--format text|markdown|json]";

/// Parse the tokens after `context`. `Err` is a usage message.
pub fn parse_args(args: &[String]) -> Result<(String, usize, usize, Format), String> {
    let mut key: Option<String> = None;
    let (mut depth, mut max, mut fmt) = (1usize, DEFAULT_MAX_BYTES, Format::Markdown);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = |flag: &str| it.next().cloned().ok_or_else(|| format!("context: {flag} needs a value"));
        match a.as_str() {
            "--depth" => depth = val("--depth")?.parse().map_err(|_| "context: --depth expects a non-negative integer".to_string())?,
            "--max-bytes" => {
                max = val("--max-bytes")?.parse().map_err(|_| "context: --max-bytes expects a positive integer".to_string())?;
                if max < MIN_MAX_BYTES {
                    return Err(format!("context: --max-bytes must be at least {MIN_MAX_BYTES}"));
                }
            }
            "--format" => {
                fmt = match val("--format")?.as_str() {
                    "text" | "markdown" => Format::Markdown,
                    "json" => Format::Json,
                    o => return Err(format!("context: unknown --format '{o}'; use text, markdown or json")),
                }
            }
            "--json" => fmt = Format::Json,
            f if f.starts_with("--") => return Err(format!("context: unknown option '{f}'")),
            _ if key.is_none() => key = Some(a.clone()),
            _ => return Err(USAGE.to_string()),
        }
    }
    Ok((key.ok_or_else(|| USAGE.to_string())?, depth, max, fmt))
}

/// `args` are the tokens after `context`. Returns the exit code.
pub fn cmd_context(elements: &[RawElement], results: Option<&ResultsData>, findings: &[Finding], config: &ValidateConfig, args: &[String]) -> i32 {
    let (key, depth, max, fmt) = match parse_args(args) {
        Ok(p) => p,
        Err(m) => {
            eprintln!("{m}");
            return 2;
        }
    };
    match build(elements, results, findings, config, &key, depth) {
        Ok(b) => {
            println!("{}", render(b, fmt, max));
            0
        }
        Err(m) => {
            eprintln!("{m}");
            1
        }
    }
}
