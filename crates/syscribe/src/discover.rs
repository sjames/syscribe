//! Feature-model discovery commands (REQ-TRS-DISC-001..005):
//!   * `features`     — feature-model overview (tree of FeatureDefs).
//!   * `feature <q>`  — single-feature card (gates, selecting configs, params).
//!   * `why-active`   — explain an element's activation under a configuration.
//!
//! All commands are dormant-aware: with no feature model they print a notice and
//! exit 0 (the discovery overview), while `feature`/`why-active` still error on a
//! genuinely unknown/unresolvable argument.

use std::collections::{HashMap, HashSet};

use serde_json::json;
use syscribe_model::{
    element::{ElementType, RawElement},
    projection::{self, SelectionOutcome},
    variability::{self, FeatureExpr},
};

fn is_type(e: &RawElement, t: ElementType) -> bool {
    e.frontmatter.element_type.as_ref() == Some(&t)
}

fn disp_id(e: &RawElement) -> String {
    e.frontmatter
        .id
        .clone()
        .unwrap_or_else(|| e.qualified_name.clone())
}

fn has_feature_model(elements: &[RawElement]) -> bool {
    elements.iter().any(|e| is_type(e, ElementType::FeatureDef))
}

/// Parameter names declared on a FeatureDef's `parameters:` list.
fn param_names(fd: &RawElement) -> Vec<String> {
    let Some(params) = &fd.frontmatter.parameters else {
        return Vec::new();
    };
    params
        .iter()
        .filter_map(|p| {
            p.as_mapping()
                .and_then(|m| m.get(serde_yaml::Value::String("name".into())))
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect()
}

/// Parameter names for human display, each annotated with its `bindingTime:` when
/// present (e.g. `motorKV [load]`). JSON output keeps the plain `param_names`.
fn param_labels(fd: &RawElement) -> Vec<String> {
    let Some(params) = &fd.frontmatter.parameters else {
        return Vec::new();
    };
    params
        .iter()
        .filter_map(|p| {
            let m = p.as_mapping()?;
            let name = m
                .get(serde_yaml::Value::String("name".into()))
                .and_then(|v| v.as_str())?;
            let bt = m
                .get(serde_yaml::Value::String("bindingTime".into()))
                .and_then(|v| v.as_str());
            Some(match bt {
                Some(bt) => format!("{} [{}]", name, bt),
                None => name.to_string(),
            })
        })
        .collect()
}

fn requires_of(fd: &RawElement) -> Vec<String> {
    match &fd.frontmatter.requires {
        None => Vec::new(),
        Some(seq) => seq
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect(),
    }
}

fn excludes_of(fd: &RawElement) -> Vec<String> {
    fd.frontmatter.excludes.clone().unwrap_or_default()
}

/// Configurations (by display id) that select `q` true. Selections keyed by a
/// FeatureDef's FEAT-* id are normalized to the qname first (REQ-TRS-ID-006).
fn configs_selecting(elements: &[RawElement], q: &str) -> Vec<String> {
    let alias = variability::feature_id_to_qname(elements);
    let mut ids: Vec<String> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::Configuration))
        .filter(|c| {
            variability::canon_selection(&c.frontmatter.feature_selections(), &alias)
                .get(q)
                .copied()
                .unwrap_or(false)
        })
        .map(disp_id)
        .collect();
    ids.sort();
    ids
}

fn total_configs(elements: &[RawElement]) -> usize {
    elements
        .iter()
        .filter(|e| is_type(e, ElementType::Configuration))
        .count()
}

/// A FeatureDef's real parent qname, matching `feature_model::build_encoding`'s
/// own `parent_of`: an explicit `parentFeature:` wins when it resolves to a
/// known FeatureDef; otherwise the nearest qname-prefix ancestor that is
/// itself a FeatureDef. `None` = top-level. A namespace segment that is *not*
/// itself a FeatureDef — a plain directory, or a `FeatureModel` sheet's own
/// qname (REQ-TRS-FM-005) — must not count as an ancestor; naively indenting
/// by raw qname-segment count (as opposed to this real chain) misrenders any
/// such feature as nested under an unrelated sibling.
fn real_parent_of(fd: &RawElement, fdef_qnames: &HashSet<String>) -> Option<String> {
    if let Some(pf) = fd.frontmatter.parent_feature.as_deref() {
        if fdef_qnames.contains(pf) {
            return Some(pf.to_string());
        }
    }
    let mut cur = fd.qualified_name.as_str();
    while let Some(idx) = cur.rfind("::") {
        cur = &cur[..idx];
        if fdef_qnames.contains(cur) {
            return Some(cur.to_string());
        }
    }
    None
}

/// Print one feature and its real (not qname-depth) descendants, depth-first,
/// siblings sorted by qname for determinism.
#[allow(clippy::too_many_arguments)]
fn print_feature_subtree(
    parent: Option<&str>,
    depth: usize,
    children: &HashMap<Option<String>, Vec<&RawElement>>,
    elements: &[RawElement],
    total: usize,
) {
    let Some(kids) = children.get(&parent.map(str::to_string)) else { return };
    for fd in kids {
        let q = &fd.qualified_name;
        let indent = "  ".repeat(depth);
        let gk = fd.frontmatter.group_kind.as_deref().unwrap_or("optional");
        let n = configs_selecting(elements, q).len();
        println!("{}- {} [{}]{} — selected in {}/{}", indent, q, gk, lifecycle_mark(elements, fd), n, total);
        if fd.frontmatter.mandatory == Some(true) {
            println!("{}    mandatory: true", indent);
        }
        let reqs = requires_of(fd);
        if !reqs.is_empty() {
            println!("{}    requires: {}", indent, reqs.join(", "));
        }
        let exc = excludes_of(fd);
        if !exc.is_empty() {
            println!("{}    excludes: {}", indent, exc.join(", "));
        }
        let params = param_labels(fd);
        if !params.is_empty() {
            println!("{}    parameters: {}", indent, params.join(", "));
        }
        print_feature_subtree(Some(q.as_str()), depth + 1, children, elements, total);
    }
}

/// ` [deprecated → X]` / ` [retired]` / ` [proposed]` for a feature that is not active
/// (`ADR-SYS-FEATLIFE-001` decision 6); empty for an active one.
fn lifecycle_mark(elements: &[RawElement], fd: &RawElement) -> String {
    use syscribe_model::feature_lifecycle::{self as fl, Lifecycle};
    let st = fl::status(fd);
    if st == Lifecycle::Active {
        return String::new();
    }
    let ends = fl::replacement_ends(elements, &fd.qualified_name);
    if ends.is_empty() {
        format!(" [{}]", st.name())
    } else {
        format!(" [{} → {}]", st.name(), ends.join(", "))
    }
}

// ── features: feature-model overview ────────────────────────────────────────

pub fn cmd_features(elements: &[RawElement], json: bool) {
    if !has_feature_model(elements) {
        if json {
            println!("{}", json!({ "note": "no feature model present", "features": [] }));
        } else {
            println!("No feature model present — nothing to show.");
        }
        return;
    }

    let mut fdefs: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::FeatureDef))
        .collect();
    fdefs.sort_by(|a, b| a.qualified_name.cmp(&b.qualified_name));
    let total = total_configs(elements);

    if json {
        let items: Vec<_> = fdefs
            .iter()
            .map(|fd| {
                let q = &fd.qualified_name;
                let mut item = json!({
                    "qualifiedName": q,
                    "groupKind": fd.frontmatter.group_kind.as_deref().unwrap_or("optional"),
                    "mandatory": fd.frontmatter.mandatory,
                    "requires": requires_of(fd),
                    "excludes": excludes_of(fd),
                    "parameters": param_names(fd),
                    "selectedIn": configs_selecting(elements, q).len(),
                    "totalConfigurations": total,
                });
                // additive (ADR-SYS-FEATLIFE-001): omitted for an active feature
                if let Some(l) = syscribe_model::feature_lifecycle::lifecycle_json(elements, fd) {
                    item["lifecycle"] = l;
                }
                item
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "schemaVersion": "1.0", "features": items })).unwrap()
        );
        return;
    }

    println!("# Feature Model");
    println!();

    // Group by *real* parent (parentFeature: override, else nearest FeatureDef
    // qname-prefix ancestor) rather than raw qname-segment count, so a feature
    // under a plain namespace directory (no FeatureDef of its own) prints as
    // the top-level feature it actually is, and a `parentFeature:`-relocated
    // feature prints nested under its real parent.
    let fdef_qnames: HashSet<String> = fdefs.iter().map(|fd| fd.qualified_name.clone()).collect();
    let mut children: HashMap<Option<String>, Vec<&RawElement>> = HashMap::new();
    for fd in &fdefs {
        children.entry(real_parent_of(fd, &fdef_qnames)).or_default().push(fd);
    }
    for kids in children.values_mut() {
        kids.sort_by(|a, b| a.qualified_name.cmp(&b.qualified_name));
    }
    print_feature_subtree(None, 0, &children, elements, total);
}

// ── feature <q>: single-feature card ────────────────────────────────────────

pub fn cmd_feature(elements: &[RawElement], arg: &str, json: bool) {
    let by_id = variability::feature_id_to_qname(elements);
    let id_qname = by_id.get(arg);
    let Some(fd) = elements.iter().find(|e| {
        is_type(e, ElementType::FeatureDef)
            && (e.qualified_name == arg
                || e.frontmatter.name.as_deref() == Some(arg)
                || id_qname.is_some_and(|q| *q == e.qualified_name))
    }) else {
        eprintln!("Error: '{}' is not a known FeatureDef (give a qualified name, a name or a FEAT-* id)", arg);
        std::process::exit(1);
    };
    let q = &fd.qualified_name;

    // Gates: elements whose effective appliesWhen (own or via an ancestor package,
    // REQ-TRS-VAR-006) names this feature as an operand.
    let gpkg = variability::package_conditions(elements);
    let mut gates: Vec<(&str, &str)> = elements
        .iter()
        .filter(|e| {
            variability::effective_expr(e, &gpkg)
                .map(|expr| expr.operands().iter().any(|o| o == q))
                .unwrap_or(false)
        })
        .map(|e| {
            (
                e.qualified_name.as_str(),
                crate::query::type_label(e.frontmatter.element_type.as_ref().unwrap_or(&ElementType::Package)),
            )
        })
        .collect();
    gates.sort();
    // GH #601 (REQ-TRS-VARVAL-002): inline entries gated by this feature or one beneath it, as `Elem.entry`.
    let entry_gates: Vec<(&str, String)> = {
        let mut v: Vec<(&str, String)> = elements
            .iter()
            .flat_map(|e| syscribe_model::variant_values::gated_entries(e, q, &by_id).into_iter().map(move |p| (e.qualified_name.as_str(), p)))
            .collect();
        v.sort();
        v
    };

    let selecting = configs_selecting(elements, q);
    let params = param_names(fd);
    let reqs = requires_of(fd);
    let exc = excludes_of(fd);
    let gk = fd.frontmatter.group_kind.as_deref().unwrap_or("optional");

    // Placeholder consumers and per-configuration parameter values (GH #267).
    let resolver = syscribe_model::resolver::Resolver::new(elements);
    let consumers = syscribe_model::placeholders::consumers(elements, &resolver, q);
    // GH #612 (REQ-TRS-BT-044 #feature): per entry, as the Gates section lists entries.
    let consumer_entries = syscribe_model::placeholders::consumer_entries(elements, &resolver, q);
    // GH #616 (REQ-TRS-BT-049 #feature): the realisations that consume the feature or a parameter, with their stage.
    let realisations = syscribe_model::realisation::feature_consumers(elements, q);
    let selecting_cfgs: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::Configuration))
        .filter(|c| {
            syscribe_model::projection::canonical_selection(elements, c).get(q.as_str()).copied() == Some(true)
        })
        .collect();
    let cfg_id = |c: &RawElement| c.frontmatter.id.clone().unwrap_or_else(|| c.qualified_name.clone());
    let values: std::collections::BTreeMap<String, std::collections::BTreeMap<String, Option<String>>> = params
        .iter()
        .map(|p| {
            let per: std::collections::BTreeMap<String, Option<String>> = selecting_cfgs
                .iter()
                .map(|c| {
                    let v = if syscribe_model::placeholders::is_derived(elements, &resolver, q, p) {
                        Some("(derived)".to_string())
                    } else {
                        syscribe_model::placeholders::value_in_config(elements, &resolver, c, q, p)
                    };
                    (cfg_id(c), v)
                })
                .collect();
            (p.clone(), per)
        })
        .collect();

    if json {
        let gate_items: Vec<_> = gates
            .iter()
            .map(|(qn, ty)| json!({ "qualifiedName": qn, "type": ty }))
            .chain(entry_gates.iter().map(|(qn, p)| json!({ "qualifiedName": qn, "type": "features entry", "entry": p })))
            .collect();
        let doc = json!({
            "schemaVersion": "1.0",
            "qualifiedName": q,
            "groupKind": gk,
            "mandatory": fd.frontmatter.mandatory,
            "requires": reqs,
            "excludes": exc,
            "parameters": params,
            "gates": gate_items,
            "selectedIn": selecting,
            "parameterConsumers": consumers,
            "parameterValues": values,
        });
        let mut doc = doc;
        // additive (GH #612): only when an entry, not the whole element, reads a parameter
        if consumer_entries != consumers {
            doc["parameterConsumerEntries"] = json!(consumer_entries);
        }
        // additive (GH #616): `""` is the feature's own selection
        if !realisations.is_empty() {
            doc["realisations"] = json!(realisations);
        }
        // additive (ADR-SYS-FEATLIFE-001 decision 6): omitted for an active feature
        if let Some(mut l) = syscribe_model::feature_lifecycle::lifecycle_json(elements, fd) {
            l["selectedBy"] = json!(syscribe_model::feature_lifecycle::selected_by(elements, q));
            doc["lifecycle"] = l;
        }
        println!("{}", serde_json::to_string_pretty(&doc).unwrap());
        return;
    }

    println!("# Feature: {}", q);
    println!();
    println!("- groupKind: {}", gk);
    let lifecycle = syscribe_model::feature_lifecycle::lifecycle_json(elements, fd);
    if let Some(l) = &lifecycle {
        println!("- status: {}", l["status"].as_str().unwrap_or(""));
        let list = |v: &serde_json::Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        if !list(&l["replacedBy"]).is_empty() {
            let end = list(&l["replacement"]);
            let chain = if end != list(&l["replacedBy"]) && !end.is_empty() { format!(" (end of the chain: {end})") } else { String::new() };
            println!("- replacedBy: {}{chain}", list(&l["replacedBy"]));
        }
    }
    if fd.frontmatter.mandatory == Some(true) {
        println!("- mandatory: true");
    }
    if !reqs.is_empty() {
        println!("- requires: {}", reqs.join(", "));
    }
    if !exc.is_empty() {
        println!("- excludes: {}", exc.join(", "));
    }
    let param_lbls = param_labels(fd);
    if !param_lbls.is_empty() {
        println!("- parameters: {}", param_lbls.join(", "));
    }
    println!();
    println!("## Gates");
    if gates.is_empty() && entry_gates.is_empty() {
        println!("(no element gates on this feature)");
    } else {
        for (qn, ty) in &gates {
            println!("- {} ({})", qn, ty);
        }
        for (qn, p) in &entry_gates {
            println!("- {qn}.{p} (inline entry)");
        }
    }
    if !params.is_empty() {
        println!();
        println!("## Consumers");
        if consumer_entries.is_empty() {
            println!("(no element references a parameter of this feature)");
        }
        for (p, els) in &consumer_entries {
            println!("- {p}: {}", els.join(", "));
        }
        println!();
        println!("## Parameter values");
        for (p, per) in &values {
            let cells: Vec<String> =
                per.iter().map(|(c, v)| format!("{c} = {}", v.as_deref().unwrap_or("(unbound)"))).collect();
            println!("- {p}: {}", if cells.is_empty() { "(no configuration selects this feature)".to_string() } else { cells.join("; ") });
        }
    }
    if !realisations.is_empty() {
        println!();
        println!("## Realisations");
        for (k, cs) in &realisations {
            let what = if k.is_empty() { "(selection)" } else { k.as_str() };
            println!("- {what}: {}", cs.join(", "));
        }
    }
    println!();
    println!("## Selected in");
    if selecting.is_empty() {
        println!("(no Configuration selects this feature)");
    } else if lifecycle.is_some() {
        // ADR-SYS-FEATLIFE-001 decision 6: by Configuration status, for a feature being withdrawn.
        for (st, cs) in syscribe_model::feature_lifecycle::selected_by(elements, q) {
            println!("- {st}: {}", cs.join(", "));
        }
    } else {
        for c in &selecting {
            println!("- {}", c);
        }
    }
}

// ── why-active: explain element activation under a configuration ─────────────

pub fn cmd_why_active(elements: &[RawElement], key: &str, config: Option<&str>, json: bool) {
    // Resolve the element by qualified name or stable id.
    let Some(elem) = elements.iter().find(|e| {
        e.qualified_name == key || e.frontmatter.id.as_deref() == Some(key)
    }) else {
        eprintln!("Error: element not found: {}", key);
        std::process::exit(1);
    };

    let Some(cfg_arg) = config else {
        eprintln!("Error: why-active requires --config <Configuration|features>");
        std::process::exit(1);
    };

    // Resolve the configuration selection. With no feature model the element is
    // always active.
    let sel = match projection::resolve_config_flag(elements, cfg_arg) {
        SelectionOutcome::Dormant => None,
        SelectionOutcome::Resolved(s) => Some(s),
        SelectionOutcome::Error(m) => {
            eprintln!("Error: {}", m);
            std::process::exit(1);
        }
    };

    // Effective condition: the element's own appliesWhen, else the nearest
    // ancestor package's (transitive package conditioning, REQ-TRS-VAR-006).
    let pkg = variability::package_conditions(elements);
    // Normalize both sides to the canonical (qname) feature key space so a FEAT-*
    // id reference behaves identically to the qname (REQ-TRS-ID-006).
    let feat_alias = variability::feature_id_to_qname(elements);
    let sel = sel.map(|s| variability::canon_selection(&s, &feat_alias));
    let eff = variability::effective_applies_when(elem, &pkg);
    let aw_source: Option<String> = eff.as_ref().and_then(|(_, src)| src.clone());
    let expr: Option<FeatureExpr> = eff
        .as_ref()
        .and_then(|(v, _)| variability::applies_when_expr(v).ok().flatten())
        .map(|e| e.canonicalize(&|q: &str| variability::canon_feature_ref(q, &feat_alias)));

    // Build the verdict.
    let (verdict, referenced): (&str, Vec<(String, bool)>) = match (&expr, &sel) {
        (None, _) => ("always active", Vec::new()),
        (Some(e), None) => {
            // No feature model — element treated as always active.
            ("always active", e.operands().into_iter().map(|o| (o, false)).collect())
        }
        (Some(e), Some(s)) => {
            let active = e.eval(&|q: &str| s.get(q).copied().unwrap_or(false));
            let refs: Vec<(String, bool)> = e
                .operands()
                .into_iter()
                .map(|o| {
                    let v = s.get(&o).copied().unwrap_or(false);
                    (o, v)
                })
                .collect();
            (if active { "active" } else { "inactive" }, refs)
        }
    };

    let aw_str = eff
        .as_ref()
        .map(|(v, _)| render_aw(v))
        .unwrap_or_else(|| "(none)".to_string());

    if json {
        let refs: Vec<_> = referenced
            .iter()
            .map(|(q, v)| json!({ "feature": q, "selected": v }))
            .collect();
        let doc = json!({
            "element": elem.qualified_name,
            "appliesWhen": aw_str,
            "appliesWhenSource": aw_source.clone().map(|p| format!("package {}", p)),
            "config": cfg_arg,
            "references": refs,
            "verdict": verdict,
        });
        println!("{}", serde_json::to_string_pretty(&doc).unwrap());
    } else {
        println!("# why-active: {}", elem.qualified_name);
        println!();
        println!("- appliesWhen: {}", aw_str);
        if let Some(src) = &aw_source {
            println!("- inherited from: package {}", src);
        }
        println!("- config: {}", cfg_arg);
        if !referenced.is_empty() {
            println!("- referenced feature selections:");
            for (q, v) in &referenced {
                println!("    {} = {}", q, v);
            }
        }
        println!();
        println!("Verdict: {}", verdict);
    }
}

fn render_aw(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::String(s) => s.clone(),
        serde_yaml::Value::Sequence(seq) => seq
            .iter()
            .filter_map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join(" and "),
        other => format!("{:?}", other),
    }
}
