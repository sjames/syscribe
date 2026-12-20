//! `meta` — the stereotype report (`REQ-TRS-META-052`, GH #379): which elements apply a stereotype,
//! grouped by one of its tagged values. The compliance worklist (`Regulatory` by `status`) is one call.
//! The MCP `meta` tool (`REQ-TRS-META-062`) returns the same data: [`report`] computes it, [`Report::json`]
//! and [`Report::print`] render it.

use std::collections::BTreeMap;

use serde_json::{json, Value};
use syscribe_model::element::RawElement;
use syscribe_model::resolver::Resolver;
use syscribe_model::tagged_values as tv;

/// What `meta` found.
pub enum Report {
    /// No `--def`: the applications of every stereotype, most first.
    Definitions(Vec<(String, usize)>),
    /// `--def` alone: the elements that apply it (or a specialisation); a `features:` entry that applies it is listed
    /// as `<Owner>.<feature>` and also in `features` as `(owner, feature)` (GH #599, REQ-TRS-USAGE-008).
    Def { def: String, count: usize, elements: Vec<String>, features: Vec<(String, String)> },
    /// `--def` with `--group-by`: the same, grouped by a tagged value, largest group first.
    Grouped { def: String, group_by: String, count: usize, groups: Vec<Group> },
}

/// One `--group-by` group: its value, its carriers, and the `(owner, feature)` of the entries among them.
pub type Group = (Option<String>, Vec<String>, Vec<(String, String)>);

/// The `metadata:` lists of an element's `features:` entries, at any depth, with the entry's dotted path.
fn entry_metadata(list: &[serde_yaml::Value], prefix: &str, out: &mut Vec<(String, Option<Vec<serde_yaml::Value>>)>) {
    for (i, v) in list.iter().enumerate() {
        let Some(m) = v.as_mapping() else { continue };
        let seg = m.get("name").and_then(|n| n.as_str()).map(str::to_string).unwrap_or_else(|| format!("#{}", i + 1));
        let path = if prefix.is_empty() { seg } else { format!("{prefix}.{seg}") };
        if let Some(meta) = m.get("metadata").and_then(|x| x.as_sequence()) {
            out.push((path.clone(), Some(meta.clone())));
        }
        if let Some(sub) = m.get("features").and_then(|x| x.as_sequence()) {
            entry_metadata(sub, &path, out);
        }
    }
}

/// Every application of an element: its own (with derived ones) as `(None, app)`, then those of its `features:`
/// entries as `(Some(path), app)`.
fn applications(elements: &[RawElement], resolver: &Resolver, e: &RawElement) -> Vec<(Option<String>, tv::EffectiveApp)> {
    let mut out: Vec<(Option<String>, tv::EffectiveApp)> = tv::effective_applications(elements, resolver, e).into_iter().map(|a| (None, a)).collect();
    if e.frontmatter.element_type != Some(syscribe_model::element::ElementType::Configuration) {
        let mut lists = Vec::new();
        entry_metadata(e.frontmatter.features.as_deref().unwrap_or_default(), "", &mut lists);
        for (path, meta) in lists {
            out.extend(tv::applications_from(elements, resolver, &meta).into_iter().map(|a| (Some(path.clone()), a)));
        }
    }
    out
}

fn value_text(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::String(s) => s.clone(),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        other => serde_yaml::to_string(other).unwrap_or_default().trim().to_string(),
    }
}

/// Compute the report. `Err` is a usage error: an unknown `def`.
pub fn report(elements: &[RawElement], def_name: Option<&str>, group_by: Option<&str>) -> Result<Report, String> {
    let resolver = Resolver::new(elements);
    let carriers: Vec<&RawElement> = elements.iter().filter(|e| !e.file_path.starts_with(tv::BUILTIN_PREFIX)).collect();

    let Some(def_name) = def_name else {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for e in &carriers {
            for (_, a) in applications(elements, &resolver, e) {
                *counts.entry(a.def).or_default() += 1;
            }
        }
        let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        return Ok(Report::Definitions(rows));
    };

    let Some(def) = tv::find_metadata_def(elements, &resolver, def_name) else {
        return Err(format!("--def '{def_name}' is not a MetadataDef of the model"));
    };
    let want = def.qualified_name.clone();
    // (group value, carrier) for every application of the definition or a specialisation of it.
    let mut groups: BTreeMap<Option<String>, (Vec<String>, Vec<(String, String)>)> = BTreeMap::new();
    let mut total = 0usize;
    for e in &carriers {
        for (path, a) in applications(elements, &resolver, e).into_iter().filter(|(_, a)| a.lineage.contains(&want)) {
            total += 1;
            let key = group_by.map(|k| a.values.iter().find(|(n, _)| n == k).map(|(_, v)| value_text(v)));
            let g = groups.entry(key.flatten()).or_default();
            match path {
                None => g.0.push(e.qualified_name.clone()),
                Some(p) => {
                    g.0.push(format!("{}.{p}", e.qualified_name));
                    g.1.push((e.qualified_name.clone(), p));
                }
            }
        }
    }
    for (v, f) in groups.values_mut() {
        v.sort();
        v.dedup();
        f.sort();
        f.dedup();
    }
    let mut ordered: Vec<Group> = groups.into_iter().map(|(k, (v, f))| (k, v, f)).collect();
    ordered.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    Ok(match group_by {
        None => {
            let features = ordered.iter().flat_map(|(_, _, f)| f.clone()).collect();
            Report::Def { def: want, count: total, elements: ordered.into_iter().flat_map(|(_, v, _)| v).collect(), features }
        }
        Some(k) => Report::Grouped { def: want, group_by: k.to_string(), count: total, groups: ordered },
    })
}

impl Report {
    pub fn json(&self) -> Value {
        match self {
            Report::Definitions(rows) => json!({"definitions": rows.iter().map(|(d, n)| json!({"def": d, "count": n})).collect::<Vec<_>>()}),
            Report::Def { def, count, elements, features } => {
                let mut j = json!({"def": def, "count": count, "elements": elements});
                if !features.is_empty() {
                    j["featureApplications"] = feature_json(features);
                }
                j
            }
            Report::Grouped { def, group_by, count, groups } => json!({
                "def": def,
                "groupBy": group_by,
                "count": count,
                "groups": groups
                    .iter()
                    .map(|(v, e, f)| {
                        let mut g = json!({"value": v, "count": e.len(), "elements": e});
                        if !f.is_empty() {
                            g["featureApplications"] = feature_json(f);
                        }
                        g
                    })
                    .collect::<Vec<_>>(),
            }),
        }
    }

    pub fn print(&self) {
        match self {
            Report::Definitions(rows) if rows.is_empty() => println!("No element applies a stereotype."),
            Report::Definitions(rows) => {
                println!("| Stereotype | Applications |\n|---|---|");
                for (d, n) in rows {
                    println!("| {d} | {n} |");
                }
            }
            Report::Def { def, count, elements, .. } => {
                println!("# {def}\n\n{count} application(s)\n");
                for q in elements {
                    println!("- {q}");
                }
            }
            Report::Grouped { def, group_by, count, groups } => {
                println!("# {def} by {group_by}\n\n{count} application(s)\n");
                for (v, e, _) in groups {
                    println!("## {} ({})\n", v.as_deref().unwrap_or("(unset)"), e.len());
                    for q in e {
                        println!("- {q}");
                    }
                    println!();
                }
            }
        }
    }
}

/// `[{element, feature}]`, the `featureApplications` of `--json` (additive, GH #599).
fn feature_json(f: &[(String, String)]) -> Value {
    Value::Array(f.iter().map(|(o, n)| json!({"element": o, "feature": n})).collect())
}

fn flag<'a>(rest: &'a [String], name: &str) -> Option<&'a str> {
    rest.windows(2).find(|w| w[0] == name).map(|w| w[1].as_str())
}

pub fn cmd_meta(elements: &[RawElement], rest: &[String]) -> i32 {
    match report(elements, flag(rest, "--def"), flag(rest, "--group-by")) {
        Ok(r) => {
            if rest.iter().any(|a| a == "--json") {
                println!("{}", serde_json::to_string_pretty(&r.json()).unwrap());
            } else {
                r.print();
            }
            0
        }
        Err(m) => {
            eprintln!("Error: {m}");
            1
        }
    }
}
