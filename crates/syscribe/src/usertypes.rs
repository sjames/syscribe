//! `types` — the element-type inventory and the project's declared element types
//! (ADR-SYS-USERTYPE-001; REQ-TRS-USERTYPE-006/009).
//!
//! `types` prints every type in use with its count, as before; a model that declares `[types]`
//! also gets the declared vocabulary (and every ignored declaration with its `W770` reason).
//! `types --json` returns the same as the read-only MCP `element_types` tool plus the inventory.
//! `types migrate [<Type>] [--drop <field>]... [--dry-run]` rewrites former type, field and status
//! names (`renamedFrom`, `renamed`) and drops undeclared fields, through the guarded-write engine.

use std::collections::BTreeMap;
use std::path::Path;

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::user_types::{self, UserTypeRegistry};

/// Entry point; returns the exit code.
pub fn cmd_types(model_root: &Path, elements: &[RawElement], vcfg: &ValidateConfig, args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("migrate") {
        return cmd_migrate(model_root, elements, vcfg, &args[1..]);
    }
    let reg = &vcfg.user_types;
    if args.iter().any(|a| a == "--json") {
        let mut v = user_types::types_json(elements, reg);
        let mut inv: BTreeMap<String, usize> = BTreeMap::new();
        for e in elements {
            let n = e.frontmatter.element_type.as_ref().map(|t| t.name().to_string()).unwrap_or_else(|| "(untyped)".to_string());
            *inv.entry(n).or_insert(0) += 1;
        }
        v["inventory"] = serde_json::json!(inv);
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    crate::query::cmd_types(elements);
    if reg.is_declared() {
        print_declared(reg, &vcfg.link_types, elements);
    }
    0
}

fn print_declared(reg: &UserTypeRegistry, link_reg: &syscribe_model::link_types::LinkTypeRegistry, elements: &[RawElement]) {
    let counts = user_types::instance_counts(elements);
    println!();
    println!("## Declared element types");
    println!();
    if reg.is_empty() {
        println!("None valid — fix the W770 findings below.");
    }
    for t in reg.types() {
        println!("- {} ({} element{})", user_types::summary_line(t), counts.get(&t.name).copied().unwrap_or(0), if counts.get(&t.name) == Some(&1) { "" } else { "s" });
        for f in &t.fields {
            let mut extra = Vec::new();
            if f.required {
                extra.push("required".to_string());
            }
            if let Some(r) = &f.range {
                extra.push(format!("range {}", r.text));
            }
            if let Some(d) = &f.default {
                extra.push(format!("default {}", user_types::render_scalar(d)));
            }
            println!("  - `{}`: {}{}", f.name, f.type_label(), if extra.is_empty() { String::new() } else { format!(" ({})", extra.join(", ")) });
        }
        if let Some(l) = &t.links {
            let parts: Vec<String> = l
                .iter()
                .map(|n| match link_reg.get(n).and_then(|d| d.target_types.clone()) {
                    Some(tt) => format!("{n} → {}", tt.join("|")),
                    None => n.clone(),
                })
                .collect();
            println!("  - links: {}", if parts.is_empty() { "none".to_string() } else { parts.join(", ") });
        }
        if !t.trace_links.is_empty() {
            println!("  - trace fields: {}", t.trace_links.join(", "));
        }
    }
    if !reg.defects().is_empty() {
        println!();
        println!("Ignored or partly ignored (W770):");
        for d in reg.defects() {
            println!("- {d}");
        }
    }
    println!();
    println!("`syscribe help <Type>` describes one; `syscribe template <Type>` prints a skeleton.");
}

/// `types migrate [<Type>] [--drop <field>]... [--dry-run]` (REQ-TRS-USERTYPE-009).
fn cmd_migrate(model_root: &Path, elements: &[RawElement], vcfg: &ValidateConfig, args: &[String]) -> i32 {
    let mut only: Option<&str> = None;
    let mut drop: Vec<String> = Vec::new();
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--drop" => match args.get(i + 1) {
                Some(f) => {
                    drop.push(f.clone());
                    i += 1;
                }
                None => {
                    eprintln!("types migrate: --drop expects a field name");
                    return 1;
                }
            },
            "--dry-run" => {}
            other if other.starts_with("--") => {
                eprintln!("types migrate: unknown option '{other}'");
                return 1;
            }
            other => {
                if only.is_some() {
                    eprintln!("Usage: syscribe -m <root> types migrate [<Type>] [--drop <field>]... [--dry-run]");
                    return 1;
                }
                only = Some(other);
            }
        }
        i += 1;
    }
    let reg = &vcfg.user_types;
    if reg.is_empty() {
        eprintln!("types migrate: the model declares no element types (`[types]` in .syscribe.toml) — nothing to migrate.");
        return 1;
    }
    let only_decl = match only {
        Some(n) => match reg.get_ignore_case(n) {
            Some(d) => Some(d),
            None => {
                let names: Vec<&str> = reg.types().iter().map(|t| t.name.as_str()).collect();
                eprintln!("types migrate: '{n}' is not a declared element type (declared: {}).", names.join(", "));
                return 1;
            }
        },
        None => None,
    };
    if !drop.is_empty() && only_decl.is_none() {
        eprintln!("types migrate: --drop needs the type whose field it drops: `types migrate <Type> --drop <field>`.");
        return 1;
    }
    if let Some(d) = only_decl {
        for f in &drop {
            if d.field(f).is_some() {
                eprintln!("types migrate: '{f}' is a declared field of {} — only an undeclared field is dropped.", d.name);
                return 1;
            }
        }
    }

    // Every rewrite, by model-relative path.
    let mut edits: Vec<(String, String, String, Vec<String>)> = Vec::new(); // (rel, label, new, changes)
    for e in elements {
        let Some(ElementType::User(r)) = &e.frontmatter.element_type else { continue };
        let Some(decl) = reg.get(r.name()) else { continue };
        if only_decl.is_some_and(|d| d.name != decl.name) {
            continue;
        }
        if e.imported.is_some() || !Path::new(&e.file_path).starts_with(model_root) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&e.file_path) else { continue };
        if let Some((new, changes)) = user_types::migrate_text(&text, e, decl, &drop) {
            let rel = Path::new(&e.file_path).strip_prefix(model_root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| e.file_path.clone());
            let label = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
            edits.push((rel, label, new, changes.into_iter().map(|c| c.description).collect()));
        }
    }
    if edits.is_empty() {
        crate::say!("Nothing to migrate: no element uses a former type, field or status name{}.", if drop.is_empty() { "" } else { " or an undeclared field to drop" });
        return 0;
    }
    for (rel, label, _, changes) in &edits {
        println!("{label} ({rel}): {}", changes.join("; "));
    }
    let to_write: Vec<(String, String)> = edits.iter().map(|(r, _, n, _)| (r.clone(), n.clone())).collect();
    let apply = move |root: &Path| -> Result<(), String> {
        for (rel, new) in &to_write {
            std::fs::write(root.join(rel), new).map_err(|e| format!("cannot write {rel}: {e}"))?;
        }
        Ok(())
    };
    let outcome = syscribe_model::mutate::guard::guarded_write(model_root, elements, vcfg, dry_run, true, false, apply);
    if dry_run {
        if !outcome.diff.is_empty() {
            crate::provenance::record_diff(&outcome.diff);
        }
        crate::say!("--dry-run: {} file(s) would change; nothing was written.", edits.len());
        return 0;
    }
    if !outcome.written {
        eprintln!("types migrate: refused — {}", outcome.reason.unwrap_or_else(|| "the rewrite would introduce new errors".to_string()));
        for e in &outcome.new_errors {
            eprintln!("  {e:?}");
        }
        return 1;
    }
    crate::provenance::record_diff(&outcome.diff);
    crate::say!("Migrated {} file(s).", edits.len());
    0
}

// ── Stereotype templates and help (ADR-SYS-USERTYPE-001, owner decision 2) ──────────────────

/// The stereotype a `--stereotype <Def>` names, with its lineage's merged tagged values and
/// `annotates:`. `Err` names what is wrong.
struct Stereotype {
    qname: String,
    doc: String,
    specs: Vec<syscribe_model::tagged_values::FeatureSpec>,
    annotates: Option<Vec<String>>,
    lineage: Vec<String>,
}

fn stereotype(elements: &[RawElement], name: &str) -> Result<Stereotype, String> {
    use syscribe_model::tagged_values as tv;
    let resolver = syscribe_model::resolver::Resolver::new(elements);
    let def = tv::find_metadata_def(elements, &resolver, name).ok_or_else(|| {
        let defs: Vec<&str> = elements
            .iter()
            .filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::MetadataDef)))
            .filter(|e| !e.file_path.starts_with(tv::BUILTIN_PREFIX))
            .map(|e| e.qualified_name.as_str())
            .collect();
        if defs.is_empty() {
            format!("no MetadataDef '{name}' in this model (it defines none)")
        } else {
            format!("no MetadataDef '{name}' in this model; defined: {}", defs.join(", "))
        }
    })?;
    let chain = tv::lineage(elements, &resolver, def);
    Ok(Stereotype {
        qname: def.qualified_name.clone(),
        doc: def.doc.trim().to_string(),
        specs: tv::merged_specs(&chain),
        annotates: tv::effective_annotates(&chain).cloned(),
        lineage: chain.iter().map(|d| d.qualified_name.clone()).collect(),
    })
}

fn spec_hint(s: &syscribe_model::tagged_values::FeatureSpec) -> String {
    let mut parts = Vec::new();
    if let Some(t) = &s.type_ref {
        parts.push(t.clone());
    }
    if let Some(u) = &s.unit {
        parts.push(format!("in {u}"));
    }
    if let Some(ev) = &s.enum_values {
        parts.push(ev.join(" | "));
    }
    if let Some((lo, hi)) = s.range {
        parts.push(format!("range {lo}..{hi}"));
    }
    let (lo, hi) = s.mult;
    parts.push(format!("[{lo}..{}]", hi.map(|h| h.to_string()).unwrap_or_else(|| "*".into())));
    parts.join(", ")
}

fn spec_placeholder(s: &syscribe_model::tagged_values::FeatureSpec) -> String {
    use syscribe_model::tagged_values::Kind;
    if let Some(d) = &s.default {
        return serde_yaml::to_string(d).unwrap_or_default().trim().to_string();
    }
    if let Some(ev) = s.enum_values.as_ref().and_then(|v| v.first()) {
        return ev.clone();
    }
    match s.kind() {
        Kind::Integer => "0".into(),
        Kind::Real => match &s.unit {
            Some(u) => format!("\"0 {u}\""),
            None => "0.0".into(),
        },
        Kind::Boolean => "false".into(),
        Kind::Element(t) => format!("<{t}>"),
        _ => format!("<{}>", s.name),
    }
}

/// `template <Type> --stereotype <Def>`: the type's skeleton with a `metadata:` application of the
/// stereotype, each tagged value listed (required ones uncommented). Refused when the stereotype's
/// `annotates:` does not admit the type.
pub fn stereotype_template(elements: &[RawElement], base: &str, type_name: &str, def: &str) -> Result<String, String> {
    let st = stereotype(elements, def)?;
    if let Some(a) = &st.annotates {
        if !a.iter().any(|t| t.eq_ignore_ascii_case(type_name)) {
            return Err(format!("{} annotates {}, not {type_name}", st.qname, a.join(", ")));
        }
    }
    let mut block = format!("metadata:\n  - type: {}      # stereotype; `syscribe help {}`\n", st.qname, st.qname.rsplit("::").next().unwrap_or(&st.qname));
    for s in &st.specs {
        let line = format!("{}: {}   # {}", s.name, spec_placeholder(s), spec_hint(s));
        if s.mult.0 >= 1 && s.default.is_none() {
            block.push_str(&format!("    {line} (required)\n"));
        } else {
            block.push_str(&format!("    # {line}\n"));
        }
    }
    // Insert before the closing `---` of the frontmatter (or replace a commented `# metadata:` hint).
    let mut lines: Vec<&str> = base.lines().collect();
    let close = lines.iter().enumerate().skip(1).find(|(_, l)| l.trim_end() == "---").map(|(i, _)| i).ok_or("the template has no frontmatter")?;
    lines.retain(|l| !l.trim_start().starts_with("# metadata:"));
    let close = close.min(lines.iter().enumerate().skip(1).find(|(_, l)| l.trim_end() == "---").map(|(i, _)| i).unwrap_or(close));
    let mut out = lines[..close].join("\n");
    out.push('\n');
    out.push_str(&block);
    out.push_str(&lines[close..].join("\n"));
    out.push('\n');
    Ok(out)
}

/// `help <MetadataDef>`: what the stereotype annotates, its tagged values and how to apply it.
pub fn stereotype_help(elements: &[RawElement], name: &str) -> Option<String> {
    let st = stereotype(elements, name).ok()?;
    let short = st.qname.rsplit("::").next().unwrap_or(&st.qname).to_string();
    let mut o = format!("# {short} — stereotype (MetadataDef {})\n\n", st.qname);
    if !st.doc.is_empty() {
        o.push_str(&st.doc);
        o.push_str("\n\n");
    }
    if st.lineage.len() > 1 {
        o.push_str(&format!("Specialises: {}\n\n", st.lineage[1..].join(" :> ")));
    }
    o.push_str(&format!(
        "Annotates: {}\n\n",
        st.annotates.as_ref().map(|a| a.join(", ")).unwrap_or_else(|| "any element type".into())
    ));
    o.push_str("## Tagged values\n\n");
    if st.specs.is_empty() {
        o.push_str("(none)\n");
    } else {
        o.push_str("| Name | Type | Multiplicity | Default |\n|---|---|---|---|\n");
        for s in &st.specs {
            let ty = [s.type_ref.clone(), s.unit.as_ref().map(|u| format!("in {u}")), s.enum_values.as_ref().map(|v| v.join(" \\| "))]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
            let (lo, hi) = s.mult;
            let d = s.default.as_ref().map(|d| serde_yaml::to_string(d).unwrap_or_default().trim().to_string()).unwrap_or_default();
            o.push_str(&format!("| {} | {ty} | {lo}..{} | {d} |\n", s.name, hi.map(|h| h.to_string()).unwrap_or_else(|| "*".into())));
        }
    }
    let ty = st.annotates.as_ref().and_then(|a| a.first()).cloned().unwrap_or_else(|| "<Type>".into());
    o.push_str(&format!(
        "\n## Commands\n\n    syscribe -m <root> template {ty} --stereotype {short}\n    syscribe -m <root> list --where meta.{short}\n    syscribe -m <root> list --where meta.{short}.<key>=<value>\n"
    ));
    Some(o)
}
