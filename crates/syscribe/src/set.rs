//! `syscribe set <qname|id> <op>` — narrow, schema-aware mutation of a small
//! allowlist of existing element fields (issue #112).
//!
//! Deliberately narrower than the MCP `update_element` tool's arbitrary-field
//! merge: every operation here validates its own value *before* anything is
//! written — an out-of-enum `status`, a dangling `achieves`/`evidence` target
//! — so an agent-authored typo is caught at the point of the edit, not only
//! at the next full-model `validate` (which might not catch it at all, if the
//! typo doesn't happen to trip an existing rule). Every operation is a
//! line-level edit of the frontmatter — `status=` replaces one line, the
//! `.add` operations insert the new list item's lines (GH #152) — so every
//! other byte of the file, YAML comments included, is preserved: the same
//! "surgical edit" bar `move` already holds itself to for reference
//! rewriting.
//!
//! Three operations, matching the issue's own proposed shape exactly:
//!   syscribe set <id> status=<value>
//!   syscribe set <id> evidence.add ref=<id> | path=<path> | commit=<sha> [criterion=<A1>[,<A2>…]] [rationale=<text>]
//!   syscribe set <PI> acceptance.add [id=<A<n>>] text=<what the item must deliver>
//!   syscribe set <id> achieves.add <req-id>
//!   syscribe set <ADR|REQ> amendment.add kind=clarification|scope-change reason=<text> [ref=<ref>] [by=<who>] [date=<YYYY-MM-DD>]
//!   syscribe set <REQ> lintWaiver.add code=W110 reason=<text> [match=<word>] [item=<anchor|n>] [by=<who>]
//!   syscribe set <PI> completion.add [date=<YYYY-MM-DD>] [outcome=done|skipped|failed] [note=<text>] [evidence.path=<p>]
//!   syscribe set <id> recurs=<period>

use std::path::Path;

use serde_json::{json, Value};

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::frontmatter::{splice_frontmatter, split_frontmatter, yaml_scalar};
use syscribe_model::mutate::{apply_update_fields, file_unified_diff};
use syscribe_model::resolver::Resolver;
use syscribe_model::{config::ValidateConfig, validator};

/// Per-type `status:` enum — shared with `validate --hints` (`syscribe_model::hints`).
fn status_enum_for(et: &ElementType) -> Option<&'static [&'static str]> {
    syscribe_model::hints::status_vocabulary(et)
}

pub(crate) fn yaml_to_json(v: &serde_yaml::Value) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// A string rendered as a one-line YAML scalar, quoted exactly when YAML needs
/// it (so `src/a.rs` stays plain while `true`, `123` or `a: b` are quoted and
/// never re-typed on the next parse) — the same choice the full
/// re-serialisation made. A value that would need a multi-line block scalar
/// is written as a JSON (= YAML double-quoted) string instead.
pub(crate) fn line_scalar(value: &str) -> String {
    match serde_yaml::to_string(&serde_yaml::Value::String(value.to_string())) {
        Ok(s) if !s.trim_end_matches('\n').contains('\n') => s.trim_end_matches('\n').to_string(),
        _ => serde_json::to_string(value).unwrap_or_else(|_| yaml_scalar(value)),
    }
}

/// Render `items` (each one list item: its first line, then any continuation
/// lines of a mapping item) as block-sequence lines at indentation `ind`.
fn render_items(items: &[Vec<String>], ind: &str) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        for (i, line) in item.iter().enumerate() {
            if i == 0 {
                out.push(format!("{ind}- {line}"));
            } else {
                out.push(format!("{ind}  {line}"));
            }
        }
    }
    out
}

/// The lines of one already-parsed list item, as a mapping's `key: value`
/// lines or a single scalar line.
fn value_item_lines(v: &serde_yaml::Value) -> Option<Vec<String>> {
    let text = serde_yaml::to_string(v).ok()?;
    Some(text.lines().map(str::to_string).collect())
}

/// Append `new_items` to the top-level list `key:` of the frontmatter `yaml`
/// by editing only the lines of that list (GH #152) — every other line,
/// including comments, quoting and the existing items themselves, is left
/// byte-for-byte as it was. Handles an absent key (a new block list is
/// appended at the end of the frontmatter), a block list (the items are
/// inserted after its last item, at its own indentation, before any trailing
/// blank/column-0 comment lines) and a one-line inline value (`[]`, `~`, a
/// flow list or a scalar), which is rewritten as a block list. Returns `None`
/// for a layout it cannot edit line-wise (a flow list spanning several lines);
/// the caller then falls back to a full re-serialisation.
pub(crate) fn append_list_items(yaml: &str, key: &str, new_items: &[Vec<String>]) -> Option<String> {
    let lines: Vec<&str> = yaml.lines().collect();
    let key_prefix = format!("{key}:");
    let key_idx = lines.iter().position(|l| {
        l.strip_prefix(&key_prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
    });
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let Some(i) = key_idx else {
        out.push(key_prefix);
        out.extend(render_items(new_items, "  "));
        return Some(out.join("\n"));
    };
    let inline = lines[i][key_prefix.len()..].trim();
    if inline.is_empty() || inline.starts_with('#') {
        // Block list (or an empty value): the block runs over every following
        // indented, `-`-led, blank or comment line.
        let mut end = i + 1;
        while end < lines.len() {
            let l = lines[end];
            if l.trim().is_empty() || l.starts_with([' ', '\t', '-', '#']) {
                end += 1;
            } else {
                break;
            }
        }
        // Trailing blank lines and column-0 comments belong to what follows.
        while end > i + 1 && (lines[end - 1].trim().is_empty() || lines[end - 1].starts_with('#')) {
            end -= 1;
        }
        let ind = lines[i + 1..end]
            .iter()
            .find_map(|l| {
                let t = l.trim_start();
                (t.starts_with("- ") || t == "-").then(|| &l[..l.len() - t.len()])
            })
            .unwrap_or("  ");
        let rendered = render_items(new_items, ind);
        out.splice(end..end, rendered);
        return Some(out.join("\n"));
    }
    // A one-line inline value: rewrite just this line as a block list.
    let existing: Vec<serde_yaml::Value> = match serde_yaml::from_str::<serde_yaml::Value>(inline).ok()? {
        serde_yaml::Value::Null => Vec::new(),
        serde_yaml::Value::Sequence(s) => s,
        other => vec![other],
    };
    let mut items: Vec<Vec<String>> = Vec::new();
    for v in &existing {
        items.push(value_item_lines(v)?);
    }
    items.extend(new_items.iter().cloned());
    let mut replacement = vec![key_prefix];
    replacement.extend(render_items(&items, "  "));
    out.splice(i..=i, replacement);
    Some(out.join("\n"))
}

/// Append `new_items` to list `key:` in `content`'s frontmatter, line-wise
/// ([`append_list_items`]) when possible, else by re-serialising the
/// frontmatter with `full_list` as the field's new value.
pub(crate) fn append_to_list_field(
    content: &str,
    file_path: &str,
    key: &str,
    new_items: &[Vec<String>],
    full_list: Value,
) -> String {
    let (yaml_opt, _) = split_frontmatter(content);
    if let Some(yaml) = yaml_opt {
        if let Some(new_fm) = append_list_items(yaml, key, new_items) {
            return splice_frontmatter(content, yaml, &new_fm);
        }
    }
    let mut fields = serde_json::Map::new();
    fields.insert(key.to_string(), full_list);
    match apply_update_fields(content, Some(&Value::Object(fields)), None) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Cannot patch {file_path}: {e}");
            std::process::exit(1);
        }
    }
}

/// Print the would-be file content as a unified diff (or, on commit, write it),
/// returning whether anything actually changed.
pub(crate) fn preview_or_write(model_root: &Path, elem: &RawElement, new_content: &str, dry_run: bool) -> bool {
    let file_content = file_content(elem, new_content);
    let new_content = file_content.as_str();
    let rel = elem
        .file_path
        .strip_prefix(&*model_root.to_string_lossy())
        .map(|s| s.trim_start_matches(['/', '\\']))
        .unwrap_or(&elem.file_path);
    let old = std::fs::read_to_string(&elem.file_path).ok();
    let diff = file_unified_diff(rel, old.as_deref(), Some(new_content));
    if diff.is_empty() {
        crate::say!("{}: no change.", elem.qualified_name);
        return false;
    }
    if dry_run {
        crate::provenance::record_diff(&diff);
        return false;
    }
    crate::localwrite::ensure_parent(Path::new(&elem.file_path));
    if let Err(e) = syscribe_model::fsio::write(&elem.file_path, new_content) {
        eprintln!("Write failed for {}: {e}", elem.file_path);
        std::process::exit(1);
    }
    crate::provenance::record_diff(&diff);
    crate::localwrite::report(elem);
    true
}

/// `status=<value>` — validated per-type enum before anything is written.
fn cmd_set_status(
    model_root: &Path,
    elements: &[RawElement],
    elem: &RawElement,
    value: &str,
    dry_run: bool,
) {
    // A declared project type's own lifecycle (ADR-SYS-USERTYPE-001, E007).
    if let Some(ElementType::User(r)) = &elem.frontmatter.element_type {
        let vcfg = ValidateConfig::with_model_root(model_root);
        if let Some(decl) = vcfg.user_types.get(r.name()) {
            if !decl.statuses.iter().any(|s| s == value) {
                let allowed: Vec<&str> = decl.statuses.iter().map(String::as_str).collect();
                eprintln!(
                    "Refusing to set status='{}' on {} — not a status of {} (E007). Allowed: {}.{}",
                    value,
                    elem.qualified_name,
                    decl.name,
                    if allowed.is_empty() { "none (the type declares no lifecycle)".to_string() } else { allowed.join(", ") },
                    crate::suggest::did_you_mean(value, allowed.iter().copied())
                );
                std::process::exit(1);
            }
        }
    }
    if let Some(et) = &elem.frontmatter.element_type {
        if let Some(allowed) = status_enum_for(et) {
            if !allowed.contains(&value) {
                eprintln!(
                    "Refusing to set status='{}' on {} — not a valid status for {:?}. Allowed: {}.{}",
                    value,
                    elem.qualified_name,
                    et,
                    allowed.join(", "),
                    crate::suggest::did_you_mean(value, allowed.iter().copied())
                );
                std::process::exit(1);
            }
        }
    }

    crate::policy_gate::check_status(model_root, elements, elem, value);

    // PlanningItem.status=done: reuse the exact W310 check (issue #114) against
    // an in-memory candidate, rather than re-deriving it — non-blocking (matches
    // W310's own warning severity): the write still proceeds, but the agent
    // making the change sees the same thing `validate` would tell it next.
    if matches!(elem.frontmatter.element_type, Some(ElementType::PlanningItem)) && value == "done" {
        let mut candidate: Vec<RawElement> = elements.to_vec();
        for e in candidate.iter_mut() {
            if e.qualified_name == elem.qualified_name {
                e.frontmatter.status = Some(value.to_string());
            }
        }
        let vcfg = ValidateConfig::with_model_root(model_root);
        let result = validator::validate_with_config(&candidate, &vcfg);
        for f in result.findings.iter().filter(|f| f.code == "W310" && f.file == elem.file_path) {
            eprintln!("warning: {}", f.message);
        }
    }

    // A true single-line splice (not `apply_update_fields`'s full YAML
    // round-trip) so every other byte of the file — including another
    // field's quoting style — is left exactly as it was (acceptance
    // criterion: "writes only that field, byte-identical elsewhere").
    // Replaces in place when `status:` already exists (preserving field
    // order), appends it otherwise (an element with no `status:` yet).
    let content = read_doc(elem);
    let (yaml_opt, _) = split_frontmatter(&content);
    let Some(yaml) = yaml_opt else {
        eprintln!("{} has no YAML frontmatter to edit.", elem.file_path);
        std::process::exit(1);
    };
    let new_line = format!("status: {}", yaml_scalar(value));
    let mut found = false;
    let mut lines: Vec<String> = Vec::new();
    for line in yaml.lines() {
        if line.starts_with("status:") {
            lines.push(new_line.clone());
            found = true;
        } else {
            lines.push(line.to_string());
        }
    }
    if !found {
        lines.push(new_line);
    }
    let new_fm = lines.join("\n");
    let new_content = splice_frontmatter(&content, yaml, &new_fm);

    let committed = preview_or_write(model_root, elem, &new_content, dry_run);
    if committed {
        crate::say!("Set status: {value} on {}", elem.qualified_name);
    }
}

/// `custom.<field>=<value>` / `custom.<field>.add <value>` / `custom.<field>.remove <value>` on an
/// element of a declared project type (ADR-SYS-USERTYPE-001 D6, REQ-TRS-USERTYPE-007): the value is
/// checked against the field's declaration (`E770`) before anything is written; the edit replaces
/// only that key's lines under `custom_fields:`.
fn cmd_set_custom(model_root: &Path, elements: &[RawElement], elem: &RawElement, rest: &str, op_args: &[&str], dry_run: bool) {
    use syscribe_model::user_types as ut;
    let (field, op) = if let Some((f, v)) = rest.split_once('=') {
        refuse_extra(op_args, 1);
        (f, (ListOp::None, v.to_string()))
    } else if let Some(f) = rest.strip_suffix(".add").or_else(|| rest.strip_suffix(".remove")) {
        let Some(&v) = op_args.get(1) else {
            eprintln!("Usage: syscribe set <element> custom.{f}.add|remove <value>");
            std::process::exit(1);
        };
        refuse_extra(op_args, 2);
        (f, (if rest.ends_with(".add") { ListOp::Add } else { ListOp::Remove }, v.to_string()))
    } else {
        eprintln!("Usage: syscribe set <element> custom.<field>=<value> | custom.<field>.add <value> | custom.<field>.remove <value>");
        std::process::exit(1);
    };
    let vcfg = ValidateConfig::with_model_root(model_root);
    let Some(decl) = vcfg.user_types.of(elem.frontmatter.element_type.as_ref()) else {
        eprintln!(
            "Refusing: `custom_fields:` of {} is read-only through `set` — only a field declared by a project element type (`[types.<Name>.fields.<field>]`) is writable, because only a declared field can be checked.",
            elem.qualified_name
        );
        std::process::exit(1);
    };
    let Some(f) = decl.field(field) else {
        let names: Vec<&str> = decl.fields.iter().map(|f| f.name.as_str()).collect();
        eprintln!(
            "Refusing: {} declares no field '{field}'.{} Declared fields: {}.",
            decl.name,
            crate::suggest::did_you_mean(field, names.iter().copied()),
            if names.is_empty() { "none".to_string() } else { names.join(", ") }
        );
        std::process::exit(1);
    };
    let (list_op, raw) = op;
    if list_op != ListOp::None && !f.list {
        eprintln!("Refusing: {}.{field} is a single {} value, not a list — use custom.{field}=<value>.", decl.name, f.ty.name());
        std::process::exit(1);
    }
    let parse = |s: &str| -> serde_yaml::Value {
        match serde_yaml::from_str::<serde_yaml::Value>(s) {
            Ok(v @ (serde_yaml::Value::Number(_) | serde_yaml::Value::Bool(_) | serde_yaml::Value::Sequence(_))) => v,
            _ => serde_yaml::Value::String(s.to_string()),
        }
    };
    let current: Vec<serde_yaml::Value> = match ut::effective_value(&elem.frontmatter, decl, f) {
        Some((serde_yaml::Value::Sequence(v), false)) => v.clone(),
        Some((v, false)) => vec![v.clone()],
        _ => Vec::new(),
    };
    let new_value = match list_op {
        ListOp::None => parse(&raw),
        ListOp::Add => {
            let v = parse(&raw);
            if current.contains(&v) {
                crate::say!("{} already has custom.{field} '{raw}' — nothing to do.", elem.qualified_name);
                return;
            }
            let mut l = current.clone();
            l.push(v);
            serde_yaml::Value::Sequence(l)
        }
        ListOp::Remove => {
            let v = parse(&raw);
            if !current.contains(&v) {
                crate::say!("{} has no custom.{field} '{raw}' — nothing to do.", elem.qualified_name);
                return;
            }
            serde_yaml::Value::Sequence(current.iter().filter(|x| **x != v).cloned().collect())
        }
    };
    if let Some(p) = ut::check_value(f, &new_value, &vcfg.users) {
        eprintln!(
            "Refusing to set custom.{field} on {} — E770: the value {} {p} (declared: {}). Nothing was written.",
            elem.qualified_name,
            ut::render_scalar(&new_value),
            f.type_label()
        );
        std::process::exit(1);
    }
    let render = |v: &serde_yaml::Value| -> String {
        match v {
            serde_yaml::Value::String(s) => line_scalar(s),
            serde_yaml::Value::Sequence(items) => format!("[{}]", items.iter().map(|i| match i {
                serde_yaml::Value::String(s) => line_scalar(s),
                other => ut::render_scalar(other),
            }).collect::<Vec<_>>().join(", ")),
            other => ut::render_scalar(other),
        }
    };
    let content = read_doc(elem);
    let (yaml_opt, _) = split_frontmatter(&content);
    let Some(yaml) = yaml_opt else {
        eprintln!("{} has no YAML frontmatter to edit.", elem.file_path);
        std::process::exit(1);
    };
    let new_fm = set_custom_field_lines(yaml, field, &render(&new_value), &decl.renamed_fields);
    let new_content = splice_frontmatter(&content, yaml, &new_fm);
    match validate_candidate(model_root, elements, elem, &new_content) {
        Err(errs) => {
            eprintln!("Refusing to edit custom.{field} on {} — it would introduce:", elem.qualified_name);
            for e in errs {
                eprintln!("  {e}");
            }
            std::process::exit(1);
        }
        Ok(notes) => {
            for n in notes {
                eprintln!("note: {n}");
            }
        }
    }
    if preview_or_write(model_root, elem, &new_content, dry_run) {
        crate::say!("Set custom.{field} on {}", elem.qualified_name);
    }
}

/// The frontmatter `yaml` with `custom_fields.<field>` set to the one-line `value`: the key's own
/// lines (and those of a former name of it) replaced in place, else appended to the block, else a
/// new `custom_fields:` block at the end. Every other line is left as it was.
fn set_custom_field_lines(yaml: &str, field: &str, value: &str, renamed: &std::collections::BTreeMap<String, String>) -> String {
    let lines: Vec<&str> = yaml.lines().collect();
    let Some(start) = lines.iter().position(|l| l.strip_prefix("custom_fields:").is_some_and(|r| r.trim().is_empty() || r.trim_start().starts_with('#'))) else {
        let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        out.push("custom_fields:".to_string());
        out.push(format!("  {field}: {value}"));
        return out.join("\n");
    };
    let mut end = start + 1;
    while end < lines.len() && (lines[end].trim().is_empty() || lines[end].starts_with([' ', '\t']) || lines[end].trim_start().starts_with('#')) {
        end += 1;
    }
    let ind = lines[start + 1..end]
        .iter()
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| l.len() - l.trim_start().len())
        .unwrap_or(2);
    let is_key = |l: &str, k: &str| {
        l.len() - l.trim_start().len() == ind && l.trim_start().strip_prefix(k).is_some_and(|r| r.starts_with(':'))
    };
    let mut out: Vec<String> = lines[..=start].iter().map(|l| l.to_string()).collect();
    let mut done = false;
    let mut i = start + 1;
    while i < end {
        let l = lines[i];
        let old_name = renamed.iter().any(|(o, n)| n == field && is_key(l, o));
        if is_key(l, field) || old_name {
            if !done {
                out.push(format!("{}{field}: {value}", " ".repeat(ind)));
                done = true;
            }
            i += 1;
            while i < end && (lines[i].len() - lines[i].trim_start().len() > ind || lines[i].trim_start().starts_with("- ")) && !lines[i].trim().is_empty() {
                i += 1;
            }
            continue;
        }
        out.push(l.to_string());
        i += 1;
    }
    if !done {
        // After the block's last non-blank line.
        let mut at = out.len();
        while at > start + 1 && out[at - 1].trim().is_empty() {
            at -= 1;
        }
        out.insert(at, format!("{}{field}: {value}", " ".repeat(ind)));
    }
    out.extend(lines[end..].iter().map(|l| l.to_string()));
    out.join("\n")
}

/// `achieves.add <ref>` — the target must resolve to a native `Requirement` or another
/// achievable work product (mirrors `E714`/`E715`) before anything is written; appends without
/// disturbing existing order.
fn cmd_achieves_add(
    model_root: &Path,
    elements: &[RawElement],
    resolver: &Resolver,
    elem: &RawElement,
    req_ref: &str,
    dry_run: bool,
) {
    match resolver.resolve_ref(elements, req_ref) {
        None => {
            eprintln!("Refusing to add achieves '{}' on {} — it does not resolve to any model element.", req_ref, elem.qualified_name);
            std::process::exit(1);
        }
        Some(target) if !Resolver::is_achievable_target(target) => {
            eprintln!(
                "Refusing to add achieves '{}' on {} — it does not resolve to a native Requirement, SafetyGoal, CybersecurityGoal, ADR, Argument, TestPlan, or Baseline.",
                req_ref, elem.qualified_name
            );
            std::process::exit(1);
        }
        Some(_) => {}
    }

    let mut list = elem.frontmatter.achieves.clone().unwrap_or_default();
    if list.iter().any(|s| s == req_ref) {
        crate::say!("{} already achieves '{}' — nothing to do.", elem.qualified_name, req_ref);
        return;
    }
    list.push(req_ref.to_string());

    let content = syscribe_model::overlay::read_for_edit(elem);
    let new_content = append_to_list_field(
        &content,
        &elem.file_path,
        "achieves",
        &[vec![line_scalar(req_ref)]],
        json!(list),
    );
    let committed = preview_or_write(model_root, elem, &new_content, dry_run);
    if committed {
        crate::say!("Added achieves: {req_ref} on {}", elem.qualified_name);
    }
}

/// `evidence.add ref=<id> | path=<path> | commit=<sha> [rationale=<text>]` — a `ref:` must
/// resolve to some model element (mirrors `E716`'s bar; permissive by kind,
/// like `blockedBy:`); a `path:` must exist on disk under the model root or be
/// an accepted remote URI (mirrors `E717`); a `commit:` must be 7–40 hex and name one commit of
/// the model's git repository when there is one (mirrors `E728`). Appends without disturbing
/// existing evidence order.
fn cmd_evidence_add(
    model_root: &Path,
    elements: &[RawElement],
    resolver: &Resolver,
    elem: &RawElement,
    kv_args: &[&str],
    dry_run: bool,
) {
    let mut r#ref: Option<&str> = None;
    let mut path: Option<&str> = None;
    let mut commit: Option<&str> = None;
    let mut repo: Option<&str> = None;
    let mut rationale: Option<&str> = None;
    let mut criterion: Option<&str> = None;
    for a in kv_args {
        if let Some(v) = a.strip_prefix("criterion=") {
            criterion = Some(v);
        } else if let Some(v) = a.strip_prefix("ref=") {
            r#ref = Some(v);
        } else if let Some(v) = a.strip_prefix("path=") {
            path = Some(v);
        } else if let Some(v) = a.strip_prefix("commit=") {
            commit = Some(v);
        } else if let Some(v) = a.strip_prefix("repo=") {
            repo = Some(v);
        } else if let Some(v) = a.strip_prefix("rationale=") {
            rationale = Some(v);
        } else {
            eprintln!("evidence.add: unrecognized argument '{a}' (expected ref=<id>, path=<path>, commit=<sha> [repo=<dir>], criterion=<A1>[,<A2>…] or rationale=<text>)");
            std::process::exit(1);
        }
    }

    match [r#ref, path, commit].iter().filter(|v| v.is_some()).count() {
        0 => {
            eprintln!("evidence.add requires ref=<id> or path=<path> (or commit=<sha>)");
            std::process::exit(1);
        }
        1 => {}
        _ => {
            eprintln!("evidence.add: pass ref=<id> or path=<path>, not both — exactly one of ref=, path= or commit=");
            std::process::exit(1);
        }
    }

    // GH #588: `repo=` names the git repository holding the commit, so it goes only with commit=.
    if repo.is_some() && commit.is_none() {
        eprintln!("evidence.add: repo=<dir> names the git repository that holds a commit — pass it with commit=<sha> (a path into another repository is path=repo:<dir>/<path>)");
        std::process::exit(1);
    }
    // The normalised `repo:` value written to the file.
    let repo: Option<String> = match repo.map(syscribe_model::commit_evidence::check_repo_shape) {
        None => None,
        Some(Ok(r)) => Some(r),
        Some(Err(why)) => {
            eprintln!("Refusing to add evidence on {}: `repo` '{}' is malformed: {why}.", elem.qualified_name, repo.unwrap_or_default());
            std::process::exit(1);
        }
    };

    // GH #624: `criterion=` names acceptance criteria the item defines (the bar `E736` applies).
    let criteria: Vec<String> = match criterion {
        None => Vec::new(),
        Some(c) => match check_criteria(elem, c) {
            Ok(ids) => ids,
            Err(m) => {
                eprintln!("Refusing to add evidence on {}: {m}", elem.qualified_name);
                std::process::exit(1);
            }
        },
    };

    // GH #455: a commit must be well formed (7–40 hex) and, when the model is in a git repository,
    // name exactly one commit there — the bar `E728` applies; with `repo=`, in that repository (GH #588).
    let merging_commit = !criteria.is_empty() && existing_entry(elem, r#ref, path, commit, repo.as_deref()).is_some();
    if let Some(c) = commit.filter(|_| !merging_commit) {
        let mut m = serde_yaml::Mapping::new();
        m.insert(serde_yaml::Value::String("commit".into()), serde_yaml::Value::String(c.to_string()));
        if let Some(r) = &repo {
            m.insert(serde_yaml::Value::String("repo".into()), serde_yaml::Value::String(r.clone()));
        }
        let entry = serde_yaml::Value::Mapping(m);
        let check = syscribe_model::commit_evidence::CommitCheck::new(Some(model_root), [&entry]);
        if let Some(problem) = check.entry_problems(&entry).into_iter().next() {
            eprintln!("Refusing to add evidence on {}: {problem}.", elem.qualified_name);
            std::process::exit(1);
        }
        // A repository that is not checked out is only `W334` in `validate`, but `set` writes nothing
        // it cannot check (owner decision 2026-12-19): check the repository out first.
        if let Some(syscribe_model::commit_evidence::State::RepoMissing(why)) = check.entry_state(&entry) {
            eprintln!(
                "Refusing to add evidence on {}: commit '{c}' cannot be checked — {why} Check the repository out and run this again, so the commit is verified before it is recorded.",
                elem.qualified_name
            );
            std::process::exit(1);
        }
    }

    // GH #624: attributing an entry already present to criteria adds no target, so it is not re-checked.
    let merging = !criteria.is_empty() && existing_entry(elem, r#ref, path, commit, repo.as_deref()).is_some();
    if let Some(r) = r#ref.filter(|_| !merging) {
        if resolver.resolve_ref(elements, r).is_none() {
            eprintln!(
                "Refusing to add evidence ref='{}' on {} — it does not resolve to any model element.",
                r, elem.qualified_name
            );
            std::process::exit(1);
        }
    }
    if let Some(p) = path.filter(|_| !merging) {
        // GH #502: resolved exactly as `validate` resolves an evidence `path:` (and `implementedBy:`, `W023`): a
        // `repo:` path is repository-relative, `model:` and a bare path are model-relative, a URI or a package
        // reference is external. Without this, code outside a model that is a subfolder of its repository could
        // only be named with `../`.
        let config = syscribe_model::config::ValidateConfig::with_model_root(model_root);
        if !syscribe_model::validator::evidence_path_resolves(&config, p) {
            let shown = match config.classify_source(p) {
                syscribe_model::config::SourceLocation::Local(pb) => format!(" (looked for {})", pb.display()),
                _ => String::new(),
            };
            eprintln!(
                "Refusing to add evidence path='{}' on {} — it does not exist on disk{shown} (and is not a remote URI). A repository-relative path is written `repo:<path>`.",
                p, elem.qualified_name
            );
            std::process::exit(1);
        }
    }

    // An entry naming the same `ref:`/`path:` target already exists: a
    // reported no-op, like `achieves.add` on an existing requirement (GH
    // #152) — the existing entry (and its rationale) is kept as authored.
    let Some((target_key, target)) = r#ref.map(|r| ("ref", r)).or(path.map(|p| ("path", p))).or(commit.map(|c| ("commit", c))) else {
        eprintln!("evidence.add requires ref=<id> or path=<path> (or commit=<sha>)");
        std::process::exit(1);
    };
    let existing = elem.frontmatter.evidence.as_deref().unwrap_or(&[]);
    if let Some(at) = existing_entry(elem, r#ref, path, commit, repo.as_deref()) {
        // GH #624 (REQ-TRS-PLANITEM-018 #merge): with `criterion=`, the ids are added to that entry instead.
        if !criteria.is_empty() {
            merge_criteria(model_root, elem, existing, at, &criteria, target_key, target, dry_run);
            return;
        }
        crate::say!(
            "{} already has evidence {}='{}' — nothing to do.",
            elem.qualified_name, target_key, target
        );
        return;
    }

    let mut entry = serde_json::Map::new();
    let mut entry_lines = vec![format!("{target_key}: {}", line_scalar(target))];
    entry.insert(target_key.to_string(), Value::String(target.to_string()));
    if let Some(r) = &repo {
        entry.insert("repo".to_string(), Value::String(r.clone()));
        entry_lines.push(format!("repo: {}", line_scalar(r)));
    }
    if !criteria.is_empty() {
        entry.insert("criterion".to_string(), criterion_json(&criteria));
        entry_lines.push(format!("criterion: {}", criterion_text(&criteria)));
    }
    if let Some(r) = rationale {
        entry.insert("rationale".to_string(), Value::String(r.to_string()));
        entry_lines.push(format!("rationale: {}", line_scalar(r)));
    }

    let mut list: Vec<Value> = existing.iter().map(yaml_to_json).collect();
    list.push(Value::Object(entry));

    let content = syscribe_model::overlay::read_for_edit(elem);
    let new_content = append_to_list_field(&content, &elem.file_path, "evidence", &[entry_lines], json!(list));
    // GH #593: a `rationale:` makes the entry a waiver, which never counts as proof that the item is done
    // (`E719`). Said plainly — under `--dry-run` too — so it is not mistaken for a note on real evidence.
    if rationale.is_some_and(|r| !r.trim().is_empty()) {
        eprintln!(
            "note: the entry {target_key}: {target} carries a `rationale:`, so it is a waived entry: it does not count as proof that {} is done (E719). To record it as proof, add it without rationale=.",
            elem.frontmatter.id.as_deref().unwrap_or(&elem.qualified_name)
        );
    }
    let committed = preview_or_write(model_root, elem, &new_content, dry_run);
    if committed {
        let kind = if rationale.is_some_and(|r| !r.trim().is_empty()) { "waived evidence entry" } else { "evidence entry" };
        crate::say!("Added {kind} on {}", elem.qualified_name);
    }
}

/// The index of the `evidence:` entry of `elem` naming the same target as `ref=`/`path=`/`commit=` (a commit in the
/// same repository, GH #588), if any.
fn existing_entry(elem: &RawElement, r#ref: Option<&str>, path: Option<&str>, commit: Option<&str>, repo: Option<&str>) -> Option<usize> {
    let (target_key, target) = r#ref.map(|r| ("ref", r)).or(path.map(|p| ("path", p))).or(commit.map(|c| ("commit", c)))?;
    elem.frontmatter.evidence.as_deref().unwrap_or(&[]).iter().position(|e| {
        if target_key == "commit" {
            // The same hash in another repository is another entry (GH #588).
            let same_repo = match (syscribe_model::commit_evidence::repo_field(e), repo) {
                (None, None) => true,
                (Some(Ok(a)), Some(b)) => a == b,
                _ => false,
            };
            return same_repo && syscribe_model::commit_evidence::commit_value(e).is_some_and(|c| c.eq_ignore_ascii_case(target));
        }
        e.as_mapping().and_then(|m| m.get(serde_yaml::Value::String(target_key.to_string()))).and_then(|v| v.as_str()) == Some(target)
    })
}

/// The ids of `criterion=<A1>[,<A2>…]`, each an `A<n>` the PlanningItem `elem` defines (GH #624); `Err` is
/// `E736`'s message.
fn check_criteria(elem: &RawElement, raw: &str) -> Result<Vec<String>, String> {
    use syscribe_model::acceptance;
    let item = elem.frontmatter.id.as_deref().unwrap_or(&elem.qualified_name);
    if elem.frontmatter.element_type != Some(ElementType::PlanningItem) {
        return Err("only a PlanningItem's evidence names acceptance criteria (criterion=).".to_string());
    }
    let defined: Vec<String> = acceptance::parse(elem).0.into_iter().map(|c| c.id).collect();
    let mut ids: Vec<String> = Vec::new();
    for id in raw.split(',').map(str::trim) {
        if !acceptance::is_criterion_id(id) {
            return Err(format!("criterion `{id}` is not a criterion id (`A1`, `A2`, …) (E736)."));
        }
        if !defined.iter().any(|d| d == id) {
            let known = if defined.is_empty() {
                format!("{item} declares no `acceptance:` criteria — add one first with `syscribe set {item} acceptance.add text=…`")
            } else {
                format!("defined: {}", defined.join(", "))
            };
            return Err(format!("criterion {id} is not one {item} defines ({known}) (E736)."));
        }
        if !ids.iter().any(|x| x == id) {
            ids.push(id.to_string());
        }
    }
    if ids.is_empty() {
        return Err("criterion= names no criterion (E736).".to_string());
    }
    Ok(ids)
}

/// `criterion:` as written: a scalar for one id, a flow list for several.
fn criterion_text(ids: &[String]) -> String {
    if ids.len() == 1 {
        ids[0].clone()
    } else {
        format!("[{}]", ids.join(", "))
    }
}

fn criterion_json(ids: &[String]) -> Value {
    if ids.len() == 1 {
        json!(ids[0])
    } else {
        json!(ids)
    }
}

/// Add `criteria` to the `criterion:` of the existing evidence entry `at` (GH #624, `REQ-TRS-PLANITEM-018` #merge):
/// only that key's line changes (or one line is added to the entry); every other key of the entry and every
/// other byte is kept. Ids the entry names already are a reported no-op.
#[allow(clippy::too_many_arguments)]
fn merge_criteria(model_root: &Path, elem: &RawElement, existing: &[serde_yaml::Value], at: usize, criteria: &[String], target_key: &str, target: &str, dry_run: bool) {
    let had = match syscribe_model::acceptance::entry_criteria(&existing[at]) {
        Ok(h) => h,
        Err(why) => {
            eprintln!("Refusing to add criteria to evidence {target_key}='{target}' on {}: its {why} (E736); fix it first.", elem.qualified_name);
            std::process::exit(1);
        }
    };
    let mut ids = had.clone();
    for c in criteria {
        if !ids.contains(c) {
            ids.push(c.clone());
        }
    }
    if ids.len() == had.len() {
        crate::say!("{} already has evidence {}='{}' naming {} — nothing to do.", elem.qualified_name, target_key, target, criteria.join(", "));
        return;
    }
    let content = syscribe_model::overlay::read_for_edit(elem);
    let (yaml, _) = split_frontmatter(&content);
    let patched = yaml.and_then(|y| patch_entry_key(y, "evidence", at, "criterion", &criterion_text(&ids), &criterion_json(&ids)).map(|n| (y, n)));
    let new_content = match patched {
        Some((y, n)) => splice_frontmatter(&content, y, &n),
        None => {
            // A layout this cannot patch line-wise: re-serialise the frontmatter with the new list.
            let mut list: Vec<Value> = existing.iter().map(yaml_to_json).collect();
            if let Some(Value::Object(m)) = list.get_mut(at) {
                m.insert("criterion".into(), criterion_json(&ids));
            }
            let mut fields = serde_json::Map::new();
            fields.insert("evidence".into(), json!(list));
            match apply_update_fields(&content, Some(&Value::Object(fields)), None) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("Cannot patch {}: {e}", elem.file_path);
                    std::process::exit(1);
                }
            }
        }
    };
    if preview_or_write(model_root, elem, &new_content, dry_run) {
        crate::say!("Evidence {target_key}: {target} on {} now names {}", elem.qualified_name, ids.join(", "));
    }
}

/// Set `key: <raw>` on entry `index` of the top-level block list `list_key:` in the frontmatter `yaml`, touching
/// only that entry: the key's own line is replaced when it holds a one-line value, else one line is added at the
/// end of the entry. `None` when the layout is not one this can edit with confidence (a flow list, a multi-line
/// value) — the caller re-serialises. The result is read back and must carry `expect` at that key.
fn patch_entry_key(yaml: &str, list_key: &str, index: usize, key: &str, raw: &str, expect: &Value) -> Option<String> {
    let indent_of = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
    let lines: Vec<&str> = yaml.lines().collect();
    let head = format!("{list_key}:");
    let k = lines.iter().position(|l| l.strip_prefix(head.as_str()).is_some_and(|r| r.trim().is_empty() || r.trim().starts_with('#')))?;
    let mut end = k + 1;
    while end < lines.len() && (lines[end].trim().is_empty() || lines[end].starts_with([' ', '\t', '-', '#'])) {
        end += 1;
    }
    while end > k + 1 && (lines[end - 1].trim().is_empty() || lines[end - 1].starts_with('#')) {
        end -= 1;
    }
    let first = (k + 1..end).find(|&i| {
        let t = lines[i].trim_start();
        t.starts_with("- ") || t == "-"
    })?;
    let dash = indent_of(lines[first]);
    let starts: Vec<usize> = (first..end)
        .filter(|&i| {
            let t = lines[i].trim_start();
            indent_of(lines[i]) == dash && (t.starts_with("- ") || t == "-")
        })
        .collect();
    let s = *starts.get(index)?;
    let e = starts.get(index + 1).copied().unwrap_or(end);
    let key_ind = dash + 2;
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let found = (s..e).find(|&i| {
        let body = if i == s { lines[i].trim_start().strip_prefix("- ").unwrap_or("") } else { lines[i].trim_start() };
        (i == s || indent_of(lines[i]) == key_ind) && body.strip_prefix(key).is_some_and(|r| r.starts_with(':'))
    });
    match found {
        Some(i) => {
            let t = lines[i].trim_start();
            let (prefix, body) = if i == s { (format!("{}- ", " ".repeat(dash)), t.strip_prefix("- ").unwrap_or(t)) } else { (" ".repeat(key_ind), t) };
            let inline = body[key.len() + 1..].trim();
            if inline.is_empty() || inline.starts_with(['|', '>']) || (i + 1 < e && indent_of(lines[i + 1]) > key_ind && !lines[i + 1].trim().is_empty()) {
                return None;
            }
            out[i] = format!("{prefix}{key}: {raw}");
        }
        None => {
            let mut last = e - 1;
            while last > s && (lines[last].trim().is_empty() || lines[last].trim_start().starts_with('#')) {
                last -= 1;
            }
            out.insert(last + 1, format!("{}{key}: {raw}", " ".repeat(key_ind)));
        }
    }
    let result = out.join("\n");
    let v: serde_yaml::Value = serde_yaml::from_str(&result).ok()?;
    let before: serde_yaml::Value = serde_yaml::from_str(yaml).ok()?;
    let list = v.get(list_key)?.as_sequence()?;
    if list.len() != before.get(list_key)?.as_sequence()?.len() || yaml_to_json(list.get(index)?.get(key)?) != *expect {
        return None;
    }
    Some(result)
}

/// `acceptance.add [id=<A<n>>] text=<t>` (GH #624, `REQ-TRS-PLANITEM-018` #acceptance-add) — appends one criterion
/// to a PlanningItem's `acceptance:`. The id defaults to the next `A<n>` above every id the item uses; an explicit
/// one must be `A<n>` and not in use. Refused (exit 1, nothing written) for an empty text or another type.
fn cmd_acceptance_add(model_root: &Path, elem: &RawElement, kv_args: &[&str], dry_run: bool) {
    let item = elem.frontmatter.id.clone().unwrap_or_else(|| elem.qualified_name.clone());
    let mut text: Option<&str> = None;
    let mut id: Option<&str> = None;
    for a in kv_args {
        if let Some(v) = a.strip_prefix("text=") {
            text = Some(v);
        } else if let Some(v) = a.strip_prefix("id=") {
            id = Some(v);
        } else {
            eprintln!("acceptance.add: unrecognized argument '{a}' (expected text=<what the item must deliver> and optionally id=<A<n>>)");
            std::process::exit(1);
        }
    }
    if elem.frontmatter.element_type != Some(ElementType::PlanningItem) {
        eprintln!("Refusing: {item} is not a PlanningItem — only a PlanningItem has acceptance criteria (a product obligation belongs in a Requirement).");
        std::process::exit(1);
    }
    let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        eprintln!("acceptance.add needs a non-empty text=<what the item must deliver>");
        std::process::exit(1);
    };
    let existing: Vec<serde_yaml::Value> = match &elem.frontmatter.acceptance {
        None | Some(serde_yaml::Value::Null) => Vec::new(),
        Some(serde_yaml::Value::Sequence(s)) => s.clone(),
        Some(_) => {
            eprintln!("Refusing: `acceptance:` on {item} is not a list; fix that (E734) before adding criteria.");
            std::process::exit(1);
        }
    };
    let used: Vec<String> = existing.iter().filter_map(|v| v.get("id").and_then(|x| x.as_str()).map(String::from)).collect();
    let id = match id {
        Some(i) if !syscribe_model::acceptance::is_criterion_id(i) => {
            eprintln!("Refusing: `{i}` is not a criterion id (expected `A1`, `A2`, …).");
            std::process::exit(1);
        }
        Some(i) if used.iter().any(|u| u == i) => {
            eprintln!("Refusing: {item} already has criterion {i}; an id is never reused for another criterion (leave id= out to take the next one).");
            std::process::exit(1);
        }
        Some(i) => i.to_string(),
        None => format!("A{}", used.iter().filter_map(|u| u.strip_prefix('A').and_then(|n| n.parse::<u64>().ok())).max().unwrap_or(0) + 1),
    };
    let mut list: Vec<Value> = existing.iter().map(yaml_to_json).collect();
    list.push(json!({"id": id, "text": text}));
    let content = syscribe_model::overlay::read_for_edit(elem);
    let new_content = append_to_list_field(&content, &elem.file_path, "acceptance", &[vec![format!("id: {id}"), format!("text: {}", line_scalar(text))]], json!(list));
    if elem.frontmatter.status.as_deref() == Some("done") {
        eprintln!("note: {item} is `done`, and the new criterion {id} has no evidence yet, so `validate` reports E737 until it does (`syscribe set {item} evidence.add … criterion={id}`).");
    }
    if preview_or_write(model_root, elem, &new_content, dry_run) {
        crate::say!("Added acceptance criterion {item}#{id}");
    }
}

/// `amendment.add kind=clarification|scope-change reason=<text> [ref=<ref>] [by=<who>] [date=<YYYY-MM-DD>]`
/// (GH #454) — appends one entry to an ADR's or Requirement's `amendments:`. `date` defaults to today
/// (UTC), `by` to `--by`. Refused when the element does not host amendments, a value is malformed, or
/// the `ref` resolves to nothing (the bar `E330` applies); a `scope-change` without an owner
/// reference is written with the `W325` note on stderr.
fn cmd_amendment_add(
    model_root: &Path,
    elements: &[RawElement],
    resolver: &Resolver,
    elem: &RawElement,
    kv_args: &[&str],
    dry_run: bool,
) {
    let label = elem.frontmatter.id.clone().unwrap_or_else(|| elem.qualified_name.clone());
    if !syscribe_model::amendments::hosts(elem.frontmatter.element_type.as_ref()) {
        eprintln!("Refusing: {label} is not an ADR or a Requirement — only those carry `amendments:`.");
        std::process::exit(1);
    }
    let (mut kind, mut reason, mut r#ref, mut by, mut date): (Option<&str>, Option<&str>, Option<&str>, Option<String>, Option<String>) =
        (None, None, None, None, None);
    for a in kv_args {
        if let Some(v) = a.strip_prefix("kind=") {
            kind = Some(v);
        } else if let Some(v) = a.strip_prefix("reason=") {
            reason = Some(v);
        } else if let Some(v) = a.strip_prefix("ref=") {
            r#ref = Some(v);
        } else if let Some(v) = a.strip_prefix("by=") {
            by = Some(v.to_string());
        } else if let Some(v) = a.strip_prefix("date=") {
            date = Some(v.to_string());
        } else {
            eprintln!("amendment.add: unrecognized argument '{a}' (expected kind=, reason=, ref=, by= or date=)");
            std::process::exit(1);
        }
    }
    let kinds = syscribe_model::amendments::KINDS;
    let Some(kind) = kind.filter(|k| kinds.contains(k)) else {
        eprintln!("amendment.add needs kind={} (got {})", kinds.join("|"), kind.map(|k| format!("'{k}'")).unwrap_or_else(|| "none".into()));
        std::process::exit(1);
    };
    let Some(reason) = reason.map(str::trim).filter(|r| !r.is_empty()) else {
        eprintln!("amendment.add needs a non-empty reason=<why the accepted text changed>");
        std::process::exit(1);
    };
    let Some(by) = by.or_else(|| crate::provenance::get().by.clone()).filter(|b| !b.trim().is_empty()) else {
        eprintln!("amendment.add needs who made the change: pass --by <you> (or by=<name>)");
        std::process::exit(1);
    };
    let date = date.unwrap_or_else(syscribe_model::residual_risk::today);
    if !syscribe_model::amendments::is_iso_date(&date) {
        eprintln!("amendment.add: date '{date}' is not an ISO date (YYYY-MM-DD)");
        std::process::exit(1);
    }
    let existing: Vec<Value> = match elem.frontmatter.amendments.as_ref().map(yaml_to_json) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a,
        Some(_) => {
            eprintln!("Refusing: `amendments:` on {label} is not a list; fix that (E330) before adding an amendment.");
            std::process::exit(1);
        }
    };
    if let Some(r) = r#ref {
        let entry = serde_yaml::Value::Mapping(serde_yaml::Mapping::from_iter([(
            serde_yaml::Value::String("commit".into()),
            serde_yaml::Value::String(r.to_string()),
        )]));
        let commits = syscribe_model::commit_evidence::CommitCheck::new(Some(model_root), [&entry]);
        match syscribe_model::amendments::resolve_ref(elements, resolver, &commits, r) {
            Err(why) => {
                eprintln!("Refusing to add the amendment on {label}: `ref` {why}.");
                std::process::exit(1);
            }
            Ok(t) if kind == "scope-change" => {
                let actors = syscribe_model::agent_policy::load(model_root).map(|p| p.actors).unwrap_or_default();
                if let Err(why) = syscribe_model::amendments::owner_reference(&t, &commits, &actors) {
                    eprintln!("warning W325: this scope-change has no owner reference ({why}); name the answered question, ReviewRecord or owner's commit in ref=.");
                }
            }
            Ok(_) => {}
        }
    } else if kind == "scope-change" {
        eprintln!("warning W325: a scope-change needs an owner reference — add ref=<PI-X#Qn | RR-id | commit> naming the owner's decision.");
    }

    let mut entry = serde_json::Map::new();
    let mut lines = vec![format!("date: {}", line_scalar(&date)), format!("by: {}", line_scalar(&by)), format!("reason: {}", line_scalar(reason))];
    entry.insert("date".into(), json!(date));
    entry.insert("by".into(), json!(by));
    entry.insert("reason".into(), json!(reason));
    if let Some(r) = r#ref {
        lines.push(format!("ref: {}", line_scalar(r)));
        entry.insert("ref".into(), json!(r));
    }
    lines.push(format!("kind: {kind}"));
    entry.insert("kind".into(), json!(kind));
    let mut list = existing;
    list.push(Value::Object(entry));

    let content = syscribe_model::overlay::read_for_edit(elem);
    let new_content = append_to_list_field(&content, &elem.file_path, "amendments", &[lines], json!(list));
    if preview_or_write(model_root, elem, &new_content, dry_run) {
        crate::say!("Added {kind} amendment on {label} ({date}, by {by})");
    }
}

/// `completion.add [date=<YYYY-MM-DD>] [outcome=done|skipped|failed] [note=<text>] [by=<who>]
/// [evidence.path=<p>|evidence.ref=<id>|evidence.commit=<sha>]` (`ADR-SYS-RECUR-001` D4) — appends one occurrence
/// to the `completions:` log of a recurring PlanningItem or user-type element. `date` defaults to the local date,
/// `by` to `--by`. Refused when the element does not recur or takes no log (a `doneField` type), or the entry
/// would be malformed (`E781`).
fn cmd_completion_add(model_root: &Path, elem: &RawElement, kv_args: &[&str], dry_run: bool) {
    use syscribe_model::recurrence;
    let label = elem.frontmatter.id.clone().unwrap_or_else(|| elem.qualified_name.clone());
    let reg = syscribe_model::user_types::UserTypeRegistry::load(model_root);
    let decl = reg.of(elem.frontmatter.element_type.as_ref());
    let hosts = recurrence::builtin_hosts_completions(elem.frontmatter.element_type.as_ref()) || decl.is_some_and(|d| d.recurs && d.done_field.is_none());
    if !hosts {
        let why = match decl {
            Some(d) if d.recurs => format!("its type {} records the done date in `custom_fields.{}` (doneField): `set {label} custom.{}=<YYYY-MM-DD>`", d.name, d.done_field.clone().unwrap_or_default(), d.done_field.clone().unwrap_or_default()),
            Some(d) => format!("its type {} is not declared `recurs = true`", d.name),
            None => "only a recurring PlanningItem or an element of a type declared `recurs = true` keeps a `completions:` log".to_string(),
        };
        eprintln!("Refusing: {label} takes no completions: {why}.");
        std::process::exit(1);
    }
    match elem.frontmatter.recurs.as_ref().map(recurrence::parse_recurs) {
        Some(Ok(_)) => {}
        Some(Err(e)) => {
            eprintln!("Refusing: `recurs:` on {label} is malformed (E780: {}); fix it before logging an occurrence.", e.join("; "));
            std::process::exit(1);
        }
        None => {
            eprintln!("Refusing: {label} does not recur — give it `recurs:` first (`set {label} recurs=P1M`), or set it done once with `status=done`.");
            std::process::exit(1);
        }
    }
    let (mut date, mut outcome, mut note, mut by) = (None::<String>, None::<String>, None::<String>, None::<String>);
    let mut evidence: Vec<(String, String)> = Vec::new();
    for a in kv_args {
        let Some((k, v)) = a.split_once('=') else {
            eprintln!("completion.add: unrecognized argument '{a}' (expected date=, outcome=, note=, by=, evidence.path=, evidence.ref= or evidence.commit=)");
            std::process::exit(1);
        };
        match k {
            "date" => date = Some(v.to_string()),
            "outcome" => outcome = Some(v.to_string()),
            "note" => note = Some(v.to_string()),
            "by" => by = Some(v.to_string()),
            "evidence.path" | "evidence.ref" | "evidence.commit" => evidence.push((k["evidence.".len()..].to_string(), v.to_string())),
            _ => {
                eprintln!("completion.add: unrecognized argument '{a}' (expected date=, outcome=, note=, by=, evidence.path=, evidence.ref= or evidence.commit=)");
                std::process::exit(1);
            }
        }
    }
    let date = date.unwrap_or_else(|| recurrence::local_today().to_string());
    let by = by.or_else(|| crate::provenance::get().by.clone()).filter(|b| !b.trim().is_empty());
    let mut lines = vec![format!("date: {}", line_scalar(&date))];
    let mut entry = serde_json::Map::new();
    entry.insert("date".into(), json!(date));
    if let Some(o) = &outcome {
        lines.push(format!("outcome: {}", line_scalar(o)));
        entry.insert("outcome".into(), json!(o));
    }
    if let Some(b) = &by {
        lines.push(format!("by: {}", line_scalar(b)));
        entry.insert("by".into(), json!(b));
    }
    if !evidence.is_empty() {
        lines.push("evidence:".to_string());
        let mut ev = Vec::new();
        for (k, v) in &evidence {
            lines.push(format!("  - {k}: {}", line_scalar(v)));
            ev.push(json!({ k.as_str(): v }));
        }
        entry.insert("evidence".into(), Value::Array(ev));
    }
    if let Some(n) = &note {
        lines.push(format!("note: {}", line_scalar(n)));
        entry.insert("note".into(), json!(n));
    }
    // The entry must be one `validate` accepts (E781).
    let as_yaml: serde_yaml::Value = serde_yaml::to_value(serde_json::Value::Array(vec![Value::Object(entry.clone())])).unwrap_or(serde_yaml::Value::Null);
    let users = syscribe_model::config::load_users(model_root);
    let (_, errs) = recurrence::parse_completions(&as_yaml, &users);
    if !errs.is_empty() {
        eprintln!("Refusing the occurrence on {label} (E781): {}", errs.join("; ").replace("completions entry 1", "the entry"));
        std::process::exit(1);
    }
    let existing: Vec<Value> = match elem.frontmatter.completions.as_ref().map(yaml_to_json) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a,
        Some(_) => {
            eprintln!("Refusing: `completions:` on {label} is not a list; fix that (E781) before adding an occurrence.");
            std::process::exit(1);
        }
    };
    let mut list = existing;
    list.push(Value::Object(entry));
    let content = syscribe_model::overlay::read_for_edit(elem);
    let new_content = append_to_list_field(&content, &elem.file_path, "completions", &[lines], json!(list));
    if preview_or_write(model_root, elem, &new_content, dry_run) {
        crate::say!(
            "Logged an occurrence of {label} on {date}{}{} — `syscribe due` shows the next one",
            outcome.as_deref().filter(|o| *o != "done").map(|o| format!(" ({o})")).unwrap_or_default(),
            by.map(|b| format!(", by {b}")).unwrap_or_default()
        );
    }
}

/// `recurs=<period>` (`ADR-SYS-RECUR-001` D2): sets the short form of `recurs:` as typed, after checking it parses
/// (`E780`) and that the element's type admits it. A map form is replaced by the short form.
fn cmd_set_recurs(model_root: &Path, elem: &RawElement, value: &str, dry_run: bool) {
    let label = elem.frontmatter.id.clone().unwrap_or_else(|| elem.qualified_name.clone());
    let reg = syscribe_model::user_types::UserTypeRegistry::load(model_root);
    if !syscribe_model::recurrence::hosts_recurs(elem, &reg) {
        eprintln!("Refusing: {label} cannot recur — `recurs:` is admitted on a TestCase, PlanningItem, ReviewRecord or an element of a type declared `recurs = true` in .syscribe.toml.");
        std::process::exit(1);
    }
    if let Err(e) = syscribe_model::recurrence::Period::parse(value) {
        eprintln!("Refusing recurs={value} on {label} (E780): {e}");
        std::process::exit(1);
    }
    let content = syscribe_model::overlay::read_for_edit(elem);
    let mut fields = serde_json::Map::new();
    fields.insert("recurs".to_string(), json!(value));
    let new_content = match apply_update_fields(&content, Some(&Value::Object(fields)), None) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Cannot patch {}: {e}", elem.file_path);
            std::process::exit(1);
        }
    };
    if preview_or_write(model_root, elem, &new_content, dry_run) {
        let iso = syscribe_model::recurrence::Period::parse(value).map(|p| p.iso()).unwrap_or_default();
        crate::say!("Set recurs: {value} ({iso}) on {label}");
    }
}

/// `lintWaiver.add code=W1xx reason=<text> [match=<word>] [item=<anchor|n>] [by=<who>]` (GH #586,
/// `ADR-SYS-REQLINT-001` D5) — appends one entry to a Requirement's `lintWaivers:`. `by` defaults
/// to `--by`. Refused on a non-Requirement, a code outside W110–W118, or an empty reason. With
/// `[reqLint] human_waivers = true` an agent's write is refused by the content guard.
fn cmd_lint_waiver_add(model_root: &Path, elem: &RawElement, kv_args: &[&str], dry_run: bool) {
    let label = elem.frontmatter.id.clone().unwrap_or_else(|| elem.qualified_name.clone());
    if !syscribe_model::req_lint::hosts(elem.frontmatter.element_type.as_ref()) {
        eprintln!("Refusing: {label} is not a Requirement — only a Requirement carries `lintWaivers:`.");
        std::process::exit(1);
    }
    let (mut code, mut reason, mut matched, mut item, mut by): (Option<String>, Option<&str>, Option<&str>, Option<&str>, Option<String>) = (None, None, None, None, None);
    for a in kv_args {
        if let Some(v) = a.strip_prefix("code=") {
            code = Some(v.trim().to_ascii_uppercase());
        } else if let Some(v) = a.strip_prefix("reason=") {
            reason = Some(v);
        } else if let Some(v) = a.strip_prefix("match=") {
            matched = Some(v);
        } else if let Some(v) = a.strip_prefix("item=") {
            item = Some(v);
        } else if let Some(v) = a.strip_prefix("by=") {
            by = Some(v.to_string());
        } else {
            eprintln!("lintWaiver.add: unrecognized argument '{a}' (expected code=, reason=, match=, item= or by=)");
            std::process::exit(1);
        }
    }
    let rules = syscribe_model::req_lint::RULES;
    let Some(code) = code.filter(|c| rules.contains(&c.as_str())) else {
        eprintln!("lintWaiver.add needs code=<one of {}>", rules.join(", "));
        std::process::exit(1);
    };
    let Some(reason) = reason.map(str::trim).filter(|r| !r.is_empty()) else {
        eprintln!("lintWaiver.add needs a non-empty reason=<why the wording is acceptable>");
        std::process::exit(1);
    };
    let by = by.or_else(|| crate::provenance::get().by.clone()).filter(|b| !b.trim().is_empty());
    let existing: Vec<Value> = match elem.frontmatter.lint_waivers.as_ref().map(yaml_to_json) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a,
        Some(_) => {
            eprintln!("Refusing: `lintWaivers:` on {label} is not a list; fix that (W119) before adding a waiver.");
            std::process::exit(1);
        }
    };
    let mut entry = serde_json::Map::new();
    let mut lines = vec![format!("code: {code}")];
    entry.insert("code".into(), json!(code));
    for (k, v) in [("match", matched), ("item", item)] {
        if let Some(v) = v.map(str::trim).filter(|v| !v.is_empty()) {
            lines.push(format!("{k}: {}", line_scalar(v)));
            entry.insert(k.into(), json!(v));
        }
    }
    lines.push(format!("reason: {}", line_scalar(reason)));
    entry.insert("reason".into(), json!(reason));
    if let Some(b) = &by {
        lines.push(format!("by: {}", line_scalar(b)));
        entry.insert("by".into(), json!(b));
    }
    let mut list = existing;
    list.push(Value::Object(entry));
    let content = syscribe_model::overlay::read_for_edit(elem);
    let new_content = append_to_list_field(&content, &elem.file_path, "lintWaivers", &[lines], json!(list));
    if preview_or_write(model_root, elem, &new_content, dry_run) {
        crate::say!("Added a {code} waiver on {label}{}", matched.map(|m| format!(" for '{m}'")).unwrap_or_default());
    }
}

/// Scalar fields `set <id> <field>=<value>` may edit (GH #242).
const SCALAR_FIELDS: &[&str] = &[
    "name",
    "assignedTo",
    "responsibility",
    "breakdownAdr",
    "asilLevel",
    "reqDomain",
    "reqClass",
    "requirementKind",
    "verificationMethod",
    "testLevel",
    "itemType",
    // PlanningItem urgent|high|medium|low (GH #622; E729 refuses another value), or a software part's
    // integer scheduling priority (REQ-TRS-BUD-004).
    "priority",
    "earsPattern",
];

/// List fields `set <id> <field>.add|.remove <value>` may change (GH #242; TestPlan lists GH #537).
const LIST_FIELDS: &[&str] = &[
    "tags",
    "blockedBy",
    "derivedFrom",
    "verifies",
    "satisfies",
    "confirms",
    "hazardousEvents",
    "configurations",
    "testCases",
    "runsOn",
    // A Configuration's declared overrides (GH #626, REQ-TRS-CFGVAL-014): an undeclared one is W234.
    "overrides",
    // A deprecated or retired FeatureDef's successors (ADR-SYS-FEATLIFE-001): checked before writing (E258).
    "replacedBy",
];

/// The element types a list field belongs to and the type its entries must name (GH #537):
/// `(field, holder types, entry type)`. `.add` checks both before anything is written.
const TYPED_LIST_FIELDS: &[(&str, &[ElementType], ElementType)] = &[
    ("configurations", &[ElementType::TestPlan], ElementType::Configuration),
    ("testCases", &[ElementType::TestPlan], ElementType::TestCase),
    ("runsOn", &[ElementType::TestPlan, ElementType::TestCase], ElementType::TestEnvironment),
];

/// Refuse `<field>.add <value>` when `elem` cannot hold `field`, or `value` does not name an
/// element of the type the field lists (GH #537).
fn check_typed_list_entry(elements: &[RawElement], elem: &RawElement, field: &str, value: &str) -> Result<(), String> {
    if field == "replacedBy" {
        return check_replaced_by_entry(elements, elem, value);
    }
    let Some((_, holders, entry_ty)) = TYPED_LIST_FIELDS.iter().find(|(f, _, _)| *f == field) else {
        return Ok(());
    };
    let name = |t: &ElementType| syscribe_model::baseline::element_type_name(t);
    let ty = elem.frontmatter.element_type.as_ref();
    if !ty.is_some_and(|t| holders.contains(t)) {
        return Err(format!(
            "`{field}` is a field of {}, not of {} {}",
            holders.iter().map(name).collect::<Vec<_>>().join(" and "),
            ty.map(name).unwrap_or_else(|| "this element".into()),
            elem.frontmatter.id.as_deref().unwrap_or(&elem.qualified_name)
        ));
    }
    let resolver = Resolver::new(elements);
    match resolver.resolve_ref(elements, value) {
        Some(t) if t.frontmatter.element_type.as_ref() == Some(entry_ty) => Ok(()),
        Some(t) => Err(format!(
            "'{value}' is a {}, not a {} — `{field}` lists {}s",
            t.frontmatter.element_type.as_ref().map(name).unwrap_or_else(|| "element".into()),
            name(entry_ty),
            name(entry_ty)
        )),
        None => Err(format!("'{value}' does not resolve to any element — `{field}` lists {}s", name(entry_ty))),
    }
}

/// Refuse `replacedBy.add <value>` unless `elem` is a deprecated or retired `FeatureDef` and `value` names
/// another feature that is not retired (`ADR-SYS-FEATLIFE-001` decision 2, `E258`).
fn check_replaced_by_entry(elements: &[RawElement], elem: &RawElement, value: &str) -> Result<(), String> {
    use syscribe_model::feature_lifecycle as fl;
    if elem.frontmatter.element_type != Some(ElementType::FeatureDef) {
        return Err(format!(
            "`replacedBy` is a field of a FeatureDef (and of a Term, edited by hand), not of {}",
            elem.frontmatter.id.as_deref().unwrap_or(&elem.qualified_name)
        ));
    }
    let st = fl::status(elem);
    if !st.may_be_replaced() {
        return Err(format!(
            "{} is {}: only a deprecated or retired feature names a replacement (E258) — set status=deprecated first",
            elem.qualified_name,
            st.name()
        ));
    }
    let alias = syscribe_model::variability::feature_id_to_qname(elements);
    fl::check_replacement(elements, &alias, elem, value).map(|_| ()).map_err(|m| format!("{m} (E258)"))
}

/// Remove the entry `value` from list `key:` line-wise: an item of a block list, or an entry of
/// a one-line inline value (rewritten as a block list, or `[]` when it empties). `None` when the
/// layout is one it cannot edit line-wise or the entry is not there.
fn remove_list_item(yaml: &str, key: &str, value: &str) -> Option<String> {
    let lines: Vec<&str> = yaml.lines().collect();
    let key_prefix = format!("{key}:");
    let i = lines
        .iter()
        .position(|l| l.strip_prefix(&key_prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t'])))?;
    let is_value = |v: &serde_yaml::Value| v.as_str() == Some(value);
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let inline = lines[i][key_prefix.len()..].trim();
    if inline.is_empty() || inline.starts_with('#') {
        let mut j = i + 1;
        while j < lines.len() && (lines[j].trim().is_empty() || lines[j].starts_with([' ', '\t', '-', '#'])) {
            let t = lines[j].trim_start();
            if let Some(item) = t.strip_prefix("- ") {
                let item = item.split(" #").next().unwrap_or(item).trim();
                if serde_yaml::from_str::<serde_yaml::Value>(item).ok().is_some_and(|v| is_value(&v)) {
                    out.remove(j);
                    // An emptied block list becomes `key: []`.
                    let rest_has_item = out[i + 1..].iter().take_while(|l| l.trim().is_empty() || l.starts_with([' ', '\t', '-', '#'])).any(|l| l.trim_start().starts_with('-'));
                    if !rest_has_item {
                        out[i] = format!("{key_prefix} []");
                    }
                    return Some(out.join("\n"));
                }
            }
            j += 1;
        }
        return None;
    }
    let existing: Vec<serde_yaml::Value> = match serde_yaml::from_str::<serde_yaml::Value>(inline).ok()? {
        serde_yaml::Value::Sequence(s) => s,
        serde_yaml::Value::Null => Vec::new(),
        other => vec![other],
    };
    if !existing.iter().any(is_value) {
        return None;
    }
    let mut items: Vec<Vec<String>> = Vec::new();
    for v in existing.iter().filter(|v| !is_value(v)) {
        items.push(value_item_lines(v)?);
    }
    let replacement = if items.is_empty() {
        vec![format!("{key_prefix} []")]
    } else {
        let mut r = vec![key_prefix];
        r.extend(render_items(&items, "  "));
        r
    };
    out.splice(i..=i, replacement);
    Some(out.join("\n"))
}

/// Error findings on `rel` (a model-root-relative file) in `elements`, as `(code, message)`.
fn file_errors(elements: &[RawElement], vcfg: &ValidateConfig, rel: &str) -> std::collections::BTreeSet<(String, String)> {
    validator::validate_with_config(elements, vcfg)
        .findings
        .into_iter()
        .filter(|f| f.severity == validator::Severity::Error && (f.file == rel || f.file.ends_with(&format!("/{rel}"))))
        // Configuration validity never refuses an edit (ADR-SYS-CFGVAL-001 decision 7): `validate` reports it.
        .filter(|f| !syscribe_model::feature_model::CONFIG_VALIDITY_CODES.contains(&f.code))
        .map(|f| (f.code.to_string(), f.message))
        .collect()
}

/// Apply `new_content` to a candidate copy of the model and validate it. Returns the new
/// warnings as notes, or `Err` with the new error findings on the edited file: the edit is
/// then refused before anything is written (REQ-TRS-SETGEN-001).
fn validate_candidate(
    model_root: &Path,
    elements: &[RawElement],
    elem: &RawElement,
    new_content: &str,
) -> Result<Vec<String>, Vec<String>> {
    let file_content = file_content(elem, new_content);
    let new_content = file_content.as_str();
    let rel = elem
        .file_path
        .strip_prefix(&*model_root.to_string_lossy())
        .map(|s| s.trim_start_matches(['/', '\\']).to_string());
    let Some(rel) = rel else {
        return Err(vec![format!("{} is not under the model root", elem.file_path)]);
    };
    let vcfg = ValidateConfig::with_model_root(model_root);
    // An imported element's findings move between its base and its overlay as the overlay comes and goes
    // (REQ-TRS-OVERLAY-007), so both files are compared: a finding is new only if neither had it.
    let base_rel = elements
        .iter()
        .find(|e| e.qualified_name == elem.qualified_name && e.file_path != elem.file_path)
        .and_then(|e| e.file_path.strip_prefix(&*model_root.to_string_lossy()).map(|s| s.trim_start_matches(['/', '\\']).to_string()));
    let errors_of = |els: &[RawElement]| {
        let mut errs = file_errors(els, &vcfg, &rel);
        if let Some(b) = &base_rel {
            errs.extend(file_errors(els, &vcfg, b));
        }
        errs
    };
    let base = errors_of(elements);
    let rel_apply = rel.clone();
    let content = new_content.to_string();
    let inspect = |cand: &[RawElement]| errors_of(cand);
    let (outcome, inspected) = syscribe_model::mutate::guard::guarded_write_inspect(
        model_root,
        elements,
        &vcfg,
        true,
        false,
        true,
        move |root: &Path| {
            // A planning copy, not a user-visible write: it must happen under `--dry-run` too, or the dry run would
            // validate an unchanged copy and approve edits a real run refuses.
            let target = root.join(&rel_apply);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(target, &content).map_err(|e| e.to_string())
        },
        Some(&inspect),
        |_| false,
    );
    if let Some(reason) = outcome.reason {
        return Err(vec![reason]);
    }
    let cand = inspected.unwrap_or_default();
    let new: Vec<String> = cand.difference(&base).map(|(c, m)| format!("{c}: {m}")).collect();
    if new.is_empty() {
        Ok(outcome.new_warnings.iter().map(|(c, _, m)| format!("{c}: {m}")).collect())
    } else {
        Err(new)
    }
}

/// `<field>=<value>` / `<field>.add <value>` for the schema-known fields (GH #242): a line-level
/// edit, validated on a candidate copy first.
fn cmd_set_generic(
    model_root: &Path,
    elements: &[RawElement],
    elem: &RawElement,
    field: &str,
    value: &str,
    list_op: ListOp,
    dry_run: bool,
) {
    let content = read_doc(elem);
    let (yaml_opt, _) = split_frontmatter(&content);
    let Some(yaml) = yaml_opt else {
        eprintln!("{} has no YAML frontmatter to edit.", elem.file_path);
        std::process::exit(1);
    };
    let new_content = if list_op == ListOp::Remove {
        let existing = elem_list_value(elem, field);
        if !existing.iter().any(|v| v == value) {
            crate::say!("{} has no {field} '{value}' — nothing to do.", elem.qualified_name);
            return;
        }
        match remove_list_item(yaml, field, value) {
            Some(fm) => splice_frontmatter(&content, yaml, &fm),
            None => {
                let rest: Vec<Value> = existing.iter().filter(|v| *v != value).map(|s| Value::String(s.clone())).collect();
                let mut fields = serde_json::Map::new();
                fields.insert(field.to_string(), Value::Array(rest));
                match apply_update_fields(&content, Some(&Value::Object(fields)), None) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("Cannot patch {}: {e}", elem.file_path);
                        std::process::exit(1);
                    }
                }
            }
        }
    } else if list_op == ListOp::Add {
        if let Err(m) = check_typed_list_entry(elements, elem, field, value) {
            eprintln!("Refusing to add to {field} on {}: {m}.", elem.qualified_name);
            std::process::exit(1);
        }
        let existing = elem_list_value(elem, field);
        if existing.iter().any(|v| v == value) {
            crate::say!("{} already has {field} '{value}' — nothing to do.", elem.qualified_name);
            return;
        }
        let mut list: Vec<Value> = existing.iter().map(|s| Value::String(s.clone())).collect();
        list.push(Value::String(value.to_string()));
        append_to_list_field(&content, &elem.file_path, field, &[vec![line_scalar(value)]], json!(list))
    } else {
        let new_line = format!("{field}: {}", line_scalar(value));
        let prefix = format!("{field}:");
        let mut found = false;
        let mut lines: Vec<String> = Vec::new();
        for line in yaml.lines() {
            if !found && line.strip_prefix(&prefix).is_some_and(|r| r.is_empty() || r.starts_with([' ', '\t'])) {
                lines.push(new_line.clone());
                found = true;
            } else {
                lines.push(line.to_string());
            }
        }
        if !found {
            lines.push(new_line);
        }
        splice_frontmatter(&content, yaml, &lines.join("\n"))
    };
    // A featureTree entry's link provenance lives on its sheet (`elementLinkProvenance:`), not in the entry.
    let new_content = if matches!(field, "satisfies" | "verifies" | "derivedFrom" | "refines") && feature_entry().is_none() {
        link_provenance_after(model_root, &new_content, value, list_op)
    } else {
        new_content
    };
    match validate_candidate(model_root, elements, elem, &new_content) {
        Err(errs) => {
            eprintln!("Refusing to edit {field} on {} — it would introduce:", elem.qualified_name);
            for e in errs {
                eprintln!("  {e}");
            }
            std::process::exit(1);
        }
        Ok(notes) => {
            for n in notes {
                eprintln!("note: {n}");
            }
        }
    }
    let committed = preview_or_write(model_root, elem, &new_content, dry_run);
    if committed {
        match list_op {
            ListOp::Add => crate::say!("Added '{value}' to {field} on {}", elem.qualified_name),
            ListOp::Remove => crate::say!("Removed '{value}' from {field} on {}", elem.qualified_name),
            ListOp::None => crate::say!("Set {field} on {}", elem.qualified_name),
        }
    }
}

/// `linkProvenance:` follows the link (REQ-TRS-EVCODE-006): under `[traceability] require_reviewed_links` a link an
/// agent adds is recorded as the agent's; removing the last link to a target removes its entry.
fn link_provenance_after(model_root: &Path, content: &str, target: &str, op: ListOp) -> String {
    use syscribe_model::link_provenance as lp;
    let fm = split_frontmatter(content).0.and_then(|f| syscribe_model::frontmatter::parse_frontmatter(f).ok());
    let Some(fm) = fm else { return content.to_string() };
    let has = lp::parse(&fm).0.iter().any(|(t, _)| t == target);
    let edited = match op {
        ListOp::Add if !has && crate::policy_gate::agent_active() && syscribe_model::config::reviewed_links(model_root).0 => {
            lp::with_entry(content, target, Some(&crate::linkreview::agent_entry()))
        }
        ListOp::Remove if has && !lp::links(&fm, &syscribe_model::link_types::active()).iter().any(|(_, t)| t == target) => lp::with_entry(content, target, None),
        _ => return content.to_string(),
    };
    edited.unwrap_or_else(|m| {
        eprintln!("note: `linkProvenance:` was not updated: {m}");
        content.to_string()
    })
}

/// Which list edit `cmd_set_generic` makes, if any.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ListOp {
    None,
    Add,
    Remove,
}

/// `set <id> name=<text>` (GH #502): change the human-readable label of an id-identified element. For a
/// name-identified element (`PartDef`, `Package`, `FeatureDef`, …) `name` is also the last segment of its qualified
/// name, so changing it is a rename, which `move` does and rewrites every reference for.
fn cmd_set_name(model_root: &Path, elements: &[RawElement], elem: &RawElement, value: &str, dry_run: bool) {
    let ty = elem.frontmatter.element_type.as_ref();
    if !ty.is_some_and(|t| t.is_id_identified()) {
        eprintln!(
            "Refusing to set name on {}: for a {} the name is its identity (the last segment of its qualified name), so changing it is a rename. Use `syscribe move {} <new location>`, which rewrites every reference.",
            elem.qualified_name,
            ty.map(syscribe_model::baseline::element_type_name).unwrap_or_else(|| "this element".to_string()),
            elem.qualified_name
        );
        std::process::exit(1);
    }
    let value = value.trim();
    if value.is_empty() || value.chars().any(char::is_control) {
        eprintln!("Refusing to set name on {}: a name is one non-empty line of text.", elem.qualified_name);
        std::process::exit(1);
    }
    let old = elem.frontmatter.name.clone().unwrap_or_default();
    if old == value {
        crate::say!("{} already has name '{value}' — nothing to do.", elem.qualified_name);
        return;
    }
    // Prose that quotes the old name by hand is not rewritten (there is no reference to follow); say where it is.
    if old.chars().count() >= 6 {
        let quoting: Vec<String> = elements
            .iter()
            .filter(|e| e.qualified_name != elem.qualified_name && e.doc.contains(&old))
            .map(|e| e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone()))
            .collect();
        if !quoting.is_empty() {
            let shown = quoting.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
            let more = if quoting.len() > 5 { format!(" and {} more", quoting.len() - 5) } else { String::new() };
            eprintln!("note: the old name \"{old}\" is quoted in the text of {shown}{more}; `syscribe refs`/`find` will not rewrite prose.");
        }
    }
    cmd_set_generic(model_root, elements, elem, "name", value, ListOp::None, dry_run);
}

/// The current string items of a list field (scalar or list), read from the serialised frontmatter.
fn elem_list_value(elem: &RawElement, field: &str) -> Vec<String> {
    match serde_json::to_value(&elem.frontmatter).ok().and_then(|v| v.get(field).cloned()) {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        Some(Value::String(s)) => vec![s],
        _ => Vec::new(),
    }
}

/// `set` subcommand entry point. `op_args` is every token after the target key,
/// `--dry-run` already stripped by the caller.
/// GH #542 (REQ-TRS-SETGEN-003): `set` changes one field per call. An argument left over
/// after the operation's own `takes` arguments (operation included) is refused before
/// anything is written, rather than silently dropped.
fn refuse_extra(op_args: &[&str], takes: usize) {
    // A `--flag` (e.g. `--json`) is not an operation.
    if let Some(extra) = op_args.iter().skip(takes).find(|a| !a.starts_with("--")) {
        eprintln!(
            "Refusing: `set` changes one field per call, so '{extra}' would not be applied (after `{}`). Nothing was written; run one `set` per change.",
            op_args[..takes].join(" ")
        );
        std::process::exit(1);
    }
}

thread_local! {
    /// The `featureTree:` entry (its dotted `name:`) this `set` edits in place in its sheet, when the target is
    /// one (GH #578): the writers then read and write the entry as a document of its own.
    static FEATURE_ENTRY: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn feature_entry() -> Option<String> {
    FEATURE_ENTRY.with(|e| e.borrow().clone())
}

/// The text a writer edits: the element's file, or for a `featureTree:` entry the entry as a document.
fn read_doc(elem: &RawElement) -> String {
    let content = syscribe_model::overlay::read_for_edit(elem);
    match feature_entry() {
        None => content,
        Some(entry) => syscribe_model::fileless::feature_entry_document(&content, &entry).unwrap_or_else(|m| {
            eprintln!("Refusing to edit {}: {m}. Nothing was written.", elem.qualified_name);
            std::process::exit(1);
        }),
    }
}

/// The file content a writer's edited text stands for: itself, or for a `featureTree:` entry the sheet with the
/// entry replaced.
fn file_content(elem: &RawElement, doc: &str) -> String {
    match feature_entry() {
        None => doc.to_string(),
        Some(entry) => {
            let content = syscribe_model::overlay::read_for_edit(elem);
            syscribe_model::fileless::edit_feature_entry(&content, &entry, |_| Ok(doc.to_string())).unwrap_or_else(|m| {
                eprintln!("Refusing to edit {}: {m}. Nothing was written.", elem.qualified_name);
                std::process::exit(1);
            })
        }
    }
}

/// GH #578 (REQ-TRS-SETGEN-004): an element without a file of its own. A plugin, annotated-source or SysML
/// element is refused, naming where it is authored; a `featureTree:` entry is edited in place in its sheet, for
/// the operations that apply to one.
fn check_file_less(model_root: &Path, elements: &[RawElement], elem: &RawElement, op: &str) {
    use syscribe_model::fileless::{self, Authored, WriteAction};
    if let Some(m) = fileless::write_refusal(elements, elem, model_root, WriteAction::Edit) {
        eprintln!("Refusing: {m}");
        std::process::exit(1);
    }
    let Some(Authored::FeatureTreeEntry { sheet, entry }) = fileless::authored(elements, elem, model_root) else { return };
    let sheet_file = Path::new(&sheet.file_path).strip_prefix(model_root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| sheet.file_path.clone());
    let at = format!("the entry `name: {entry}` of the `featureTree:` of {sheet_file}");
    let q = &elem.qualified_name;
    if op.starts_with("name=") {
        eprintln!(
            "Refusing to set name on {q}: its name is its place in the feature tree ({at}). Rename it with the feature editor (MCP `edit_feature` `rename`) or by editing the entry's `name:`. Nothing was written."
        );
        std::process::exit(1);
    }
    let generic = op.starts_with("status=")
        || op.split_once('=').is_some_and(|(f, _)| SCALAR_FIELDS.contains(&f))
        || op.strip_suffix(".add").or_else(|| op.strip_suffix(".remove")).is_some_and(|f| LIST_FIELDS.contains(&f));
    if !generic {
        eprintln!("Refusing: `{op}` does not apply to {q}, which is {at}; edit the sheet directly. Nothing was written.");
        std::process::exit(1);
    }
    let content = syscribe_model::overlay::read_for_edit(elem);
    if let Err(m) = fileless::feature_entry_document(&content, &entry) {
        eprintln!("Refusing to edit {q}, which is {at}: {m}; edit the sheet directly. Nothing was written.");
        std::process::exit(1);
    }
    FEATURE_ENTRY.with(|e| *e.borrow_mut() = Some(entry));
}

pub fn cmd_set(
    model_root: &Path,
    elements: &[RawElement],
    resolver: &Resolver,
    target_key: &str,
    op_args: &[&str],
    dry_run: bool,
) {
    let elem = match resolver.resolve_ref(elements, target_key) {
        Some(e) => e,
        None => {
            eprintln!("Element not found: {target_key}");
            std::process::exit(1);
        }
    };
    if elem.file_path.starts_with(syscribe_model::tagged_values::BUILTIN_PREFIX) {
        eprintln!("{} is built into the tool and read-only; specialise it in your own package instead.", elem.qualified_name);
        std::process::exit(1);
    }

    crate::provenance::check_expect_hash_elem(elem);

    let Some(&op) = op_args.first() else {
        eprintln!("Usage: syscribe set <qname|id> status=<value> | evidence.add ref=<id>|path=<path>|commit=<sha> | achieves.add <req-id> | amendment.add kind=<k> reason=<text> [ref=<ref>]");
        std::process::exit(1);
    };
    check_file_less(model_root, elements, elem, op);

    // ADR-SYS-OVERLAY-001 point 6: a source-owned field of an imported element is changed only at the source;
    // every other field is written to the element's overlay (its local write target).
    if elem.imported.is_some() {
        let field = op.split_once('=').map(|(f, _)| f).unwrap_or_else(|| {
            op.strip_suffix(".add").or_else(|| op.strip_suffix(".remove")).unwrap_or(op)
        });
        crate::localwrite::refuse_source_owned(elem, field);
    }
    let view = crate::localwrite::view(model_root, elem);
    let elem: &RawElement = &view;
    crate::policy_gate::check_path(elem);

    if let Some(value) = op.strip_prefix("status=") {
        refuse_extra(op_args, 1);
        cmd_set_status(model_root, elements, elem, value, dry_run);
        return;
    }
    // ADR-SYS-USERTYPE-001 D6: a declared field of a project element type, checked against its
    // declaration before anything is written. Undeclared custom fields stay read-only.
    if let Some(rest) = op.strip_prefix("custom.") {
        cmd_set_custom(model_root, elements, elem, rest, op_args, dry_run);
        return;
    }
    if op.starts_with("question.") {
        match crate::qset::parse_op(op, &op_args[1..]) {
            Ok(parsed) => crate::qset::run(model_root, elem, &parsed, dry_run),
            Err(m) => {
                eprintln!("{m}");
                std::process::exit(1);
            }
        }
        return;
    }
    if op == "amendment.add" {
        cmd_amendment_add(model_root, elements, resolver, elem, &op_args[1..], dry_run);
        return;
    }
    if op == "completion.add" {
        cmd_completion_add(model_root, elem, &op_args[1..], dry_run);
        return;
    }
    if let Some(v) = op.strip_prefix("recurs=") {
        refuse_extra(op_args, 1);
        cmd_set_recurs(model_root, elem, v, dry_run);
        return;
    }
    if op == "lintWaiver.add" {
        cmd_lint_waiver_add(model_root, elem, &op_args[1..], dry_run);
        return;
    }
    if let Some(v) = op.strip_prefix("earsPattern=") {
        if !syscribe_model::req_lint::hosts(elem.frontmatter.element_type.as_ref()) {
            eprintln!("Refusing: only a Requirement carries `earsPattern:`.");
            std::process::exit(1);
        }
        if !syscribe_model::req_lint::EARS_PATTERNS.contains(&v) {
            eprintln!("earsPattern must be one of {} (got '{v}')", syscribe_model::req_lint::EARS_PATTERNS.join(", "));
            std::process::exit(1);
        }
    }
    if op == "acceptance.add" {
        cmd_acceptance_add(model_root, elem, &op_args[1..], dry_run);
        return;
    }
    if op == "evidence.add" {
        cmd_evidence_add(model_root, elements, resolver, elem, &op_args[1..], dry_run);
        return;
    }
    if op == "achieves.add" {
        let Some(&req_ref) = op_args.get(1) else {
            eprintln!("Usage: syscribe set <qname|id> achieves.add <req-id>");
            std::process::exit(1);
        };
        refuse_extra(op_args, 2);
        cmd_achieves_add(model_root, elements, resolver, elem, req_ref, dry_run);
        return;
    }
    if let Some((field, value)) = op.split_once('=') {
        if field == "name" || SCALAR_FIELDS.contains(&field) {
            refuse_extra(op_args, 1);
        }
        if field == "name" {
            cmd_set_name(model_root, elements, elem, value, dry_run);
            return;
        }
        if SCALAR_FIELDS.contains(&field) {
            cmd_set_generic(model_root, elements, elem, field, value, ListOp::None, dry_run);
            return;
        }
        let hint = crate::suggest::did_you_mean(field, std::iter::once("status").chain(SCALAR_FIELDS.iter().copied()));
        eprintln!(
            "Unsupported field '{field}' for `set`.{hint} Scalar fields: status, {}. List fields (`<field>.add <value>`, `<field>.remove <value>`): evidence, achieves, acceptance (`.add` only), {}.",
            SCALAR_FIELDS.join(", "),
            LIST_FIELDS.join(", ")
        );
    } else if let Some((field, list_op)) = op
        .strip_suffix(".add")
        .map(|f| (f, ListOp::Add))
        .or_else(|| op.strip_suffix(".remove").map(|f| (f, ListOp::Remove)))
        .filter(|(f, _)| LIST_FIELDS.contains(f))
    {
        let Some(&value) = op_args.get(1) else {
            let verb = if list_op == ListOp::Add { "add" } else { "remove" };
            eprintln!("Usage: syscribe set <qname|id> {field}.{verb} <value>");
            std::process::exit(1);
        };
        refuse_extra(op_args, 2);
        cmd_set_generic(model_root, elements, elem, field, value, list_op, dry_run);
        return;
    } else {
        let stem = op.strip_suffix(".add").or_else(|| op.strip_suffix(".remove")).unwrap_or(op);
        let hint = crate::suggest::did_you_mean(
            stem,
            ["evidence", "achieves", "acceptance", "amendment", "lintWaiver", "completion"].into_iter().chain(LIST_FIELDS.iter().copied()),
        );
        let hint = if hint.is_empty() || !op.ends_with(".add") { hint } else { format!("{hint} (as '<field>.add')") };
        eprintln!(
            "Unrecognized `set` operation '{op}'{hint} — expected status=<value>, <scalar>=<value>, recurs=<period>, evidence.add, achieves.add, acceptance.add, amendment.add, completion.add, lintWaiver.add or <list>.add|<list>.remove <value>. Scalar fields: {}. List fields: {}.",
            SCALAR_FIELDS.join(", "),
            LIST_FIELDS.join(", ")
        );
    }
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn appends_to_a_block_list_keeping_comments_and_indentation() {
        let yaml = "id: PI-001\n# evidence so far\nevidence:\n    # first proof\n    - ref: TC-001  # the test\n      rationale: \"waived\"\n# trailing note\nstatus: done";
        let out = append_list_items(yaml, "evidence", &[item(&["ref: TC-002"])]).unwrap();
        assert_eq!(
            out,
            "id: PI-001\n# evidence so far\nevidence:\n    # first proof\n    - ref: TC-001  # the test\n      rationale: \"waived\"\n    - ref: TC-002\n# trailing note\nstatus: done"
        );
    }

    #[test]
    fn appends_to_a_zero_indented_block_list() {
        let yaml = "achieves:\n- REQ-001\nstatus: todo";
        let out = append_list_items(yaml, "achieves", &[item(&["REQ-002"])]).unwrap();
        assert_eq!(out, "achieves:\n- REQ-001\n- REQ-002\nstatus: todo");
    }

    #[test]
    fn adds_an_absent_key_at_the_end() {
        let yaml = "id: PI-001 # keep me\nstatus: todo";
        let out = append_list_items(yaml, "evidence", &[item(&["path: src/a.rs", "rationale: \"why\""])]).unwrap();
        assert_eq!(out, "id: PI-001 # keep me\nstatus: todo\nevidence:\n  - path: src/a.rs\n    rationale: \"why\"");
    }

    #[test]
    fn rewrites_a_one_line_inline_value_as_a_block_list() {
        let yaml = "# c\nachieves: [REQ-001, REQ-002]\nstatus: todo";
        let out = append_list_items(yaml, "achieves", &[item(&["REQ-003"])]).unwrap();
        assert_eq!(out, "# c\nachieves:\n  - REQ-001\n  - REQ-002\n  - REQ-003\nstatus: todo");
        let yaml = "achieves: []\nstatus: todo";
        let out = append_list_items(yaml, "achieves", &[item(&["REQ-003"])]).unwrap();
        assert_eq!(out, "achieves:\n  - REQ-003\nstatus: todo");
        let yaml = "achieves: REQ-001";
        let out = append_list_items(yaml, "achieves", &[item(&["REQ-003"])]).unwrap();
        assert_eq!(out, "achieves:\n  - REQ-001\n  - REQ-003");
    }

    #[test]
    fn a_multi_line_flow_list_is_left_to_the_fallback() {
        let yaml = "achieves: [REQ-001,\n  REQ-002]\nstatus: todo";
        assert!(append_list_items(yaml, "achieves", &[item(&["REQ-003"])]).is_none());
    }

    #[test]
    fn a_key_that_merely_shares_a_prefix_is_not_the_list() {
        let yaml = "evidenceNote: x\nstatus: todo";
        let out = append_list_items(yaml, "evidence", &[item(&["ref: TC-001"])]).unwrap();
        assert_eq!(out, "evidenceNote: x\nstatus: todo\nevidence:\n  - ref: TC-001");
    }

    #[test]
    fn line_scalar_quotes_values_that_would_be_retyped() {
        for v in ["TC-001", "src/a.rs", "https://x.org/r.html", "true", "123", "a: b", "a b", "two\nlines", "#x"] {
            let line = format!("k: {}", line_scalar(v));
            assert!(!line.contains('\n'), "{line}");
            let back: serde_yaml::Value = serde_yaml::from_str(&line).unwrap();
            assert_eq!(back["k"].as_str(), Some(v), "{line}");
        }
        assert_eq!(line_scalar("src/a.rs"), "src/a.rs");
        assert_ne!(line_scalar("true"), "true");
    }
}
