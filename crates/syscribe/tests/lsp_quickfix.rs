//! Integration tests for the requirement quick fixes of `syscribe lsp` (GH #384).
//! Realises TC-TRS-LSP-030 .. TC-TRS-LSP-039.
//!
//! Every action is applied to a copy of the model, as an editor would apply its `WorkspaceEdit`, and the
//! copy is validated (ADR-SYS-LSP-005): the finding a quick fix answers is gone and no finding is new (a
//! file the action creates may only carry the coverage gaps of a new element, `W005`/`W104`/`W007`);
//! the draft TestCase adds nothing (its `W002`/`W305` stays until it is activated); the child refactor
//! adds only what its title names. A client that resolves `edit` gets the candidates unverified and each
//! is checked in `codeAction/resolve`.

mod common;
use common::*;

use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// A client that can create and rename files and shows disabled actions.
fn caps() -> Value {
    json!({
        "workspace": {"workspaceEdit": {"documentChanges": true, "resourceOperations": ["create", "rename"]}},
        "textDocument": {"codeAction": {"disabledSupport": true}}
    })
}

/// [`caps`], and the client resolves an action's `edit` through `codeAction/resolve`.
fn lazy_caps(disabled: bool) -> Value {
    json!({
        "workspace": {"workspaceEdit": {"documentChanges": true, "resourceOperations": ["create", "rename"]}},
        "textDocument": {"codeAction": {"disabledSupport": disabled, "resolveSupport": {"properties": ["edit"]}}}
    })
}

fn start(model: &Path, capabilities: Value, options: Value) -> Lsp {
    let mut lsp = Lsp::start(model);
    lsp.initialize_with(capabilities, options);
    lsp
}

fn actions(lsp: &mut Lsp, path: &Path) -> Vec<Value> {
    lsp.code_action(path, 0, 3).as_array().cloned().unwrap_or_default()
}

fn titles(all: &[Value]) -> Vec<String> {
    all.iter().map(|a| a["title"].as_str().unwrap_or("").to_string()).collect()
}

fn find<'a>(all: &'a [Value], pred: impl Fn(&str) -> bool) -> &'a Value {
    all.iter().find(|a| pred(a["title"].as_str().unwrap_or(""))).unwrap_or_else(|| panic!("no such action in {:#?}", titles(all)))
}

static N: AtomicU64 = AtomicU64::new(0);

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), &to).unwrap();
        }
    }
}

/// Byte offset of an LSP position (ASCII model text: characters are code units).
fn offset(text: &str, line: u64, ch: u64) -> usize {
    let mut off = 0;
    for (i, l) in text.split('\n').enumerate() {
        if i as u64 == line {
            return off + l.chars().take(ch as usize).map(char::len_utf8).sum::<usize>();
        }
        off += l.len() + 1;
    }
    text.len()
}

fn apply_edits(text: &str, edits: &[Value]) -> String {
    let mut es: Vec<(usize, usize, String)> = edits
        .iter()
        .map(|e| {
            let r = &e["range"];
            let a = offset(text, r["start"]["line"].as_u64().unwrap(), r["start"]["character"].as_u64().unwrap());
            let b = offset(text, r["end"]["line"].as_u64().unwrap(), r["end"]["character"].as_u64().unwrap());
            (a, b, e["newText"].as_str().unwrap().to_string())
        })
        .collect();
    // Same position: in array order; so apply from the end, later edits first.
    es.reverse();
    es.sort_by(|x, y| y.0.cmp(&x.0));
    let mut s = text.to_string();
    for (a, b, t) in es {
        s.replace_range(a..b, &t);
    }
    s
}

/// Where a URI of `model` lands in `copy`.
fn rebase(model: &Path, copy: &Path, uri: &str) -> PathBuf {
    let p = url_path(uri);
    let root = model.canonicalize().unwrap();
    copy.join(p.strip_prefix(&root).unwrap_or_else(|_| panic!("{} outside {}", p.display(), root.display())))
}

fn url_path(uri: &str) -> PathBuf {
    let s = uri.strip_prefix("file://").unwrap();
    PathBuf::from(s.replace("%20", " "))
}

/// A copy of `model` with `action`'s edit applied, as a client applies it, and the files it created
/// (relative to the root). Nothing is written to `model`.
fn applied(model: &Path, action: &Value) -> (PathBuf, BTreeSet<String>) {
    let copy = std::env::temp_dir().join(format!("syscribe-qf-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
    let _ = std::fs::remove_dir_all(&copy);
    copy_dir(model, &copy);
    let edit = &action["edit"];
    let mut created = BTreeSet::new();
    if let Some(changes) = edit["changes"].as_object() {
        for (uri, edits) in changes {
            let p = rebase(model, &copy, uri);
            let t = std::fs::read_to_string(&p).unwrap();
            std::fs::write(&p, apply_edits(&t, edits.as_array().unwrap())).unwrap();
        }
    }
    if let Some(ops) = edit["documentChanges"].as_array() {
        for op in ops {
            match op["kind"].as_str() {
                Some("create") => {
                    let p = rebase(model, &copy, op["uri"].as_str().unwrap());
                    assert!(!p.exists(), "create over an existing file: {}", p.display());
                    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                    std::fs::write(&p, "").unwrap();
                    created.insert(p.strip_prefix(&copy).unwrap().display().to_string());
                }
                Some("rename") => {
                    let a = rebase(model, &copy, op["oldUri"].as_str().unwrap());
                    let b = rebase(model, &copy, op["newUri"].as_str().unwrap());
                    std::fs::rename(a, b).unwrap();
                }
                Some(k) => panic!("unexpected resource operation {k}"),
                None => {
                    let p = rebase(model, &copy, op["textDocument"]["uri"].as_str().unwrap());
                    let t = std::fs::read_to_string(&p).unwrap_or_default();
                    std::fs::write(&p, apply_edits(&t, op["edits"].as_array().unwrap())).unwrap();
                }
            }
        }
    }
    (copy, created)
}

/// `(code, file relative to the root, severity)` of `validate --json` (with `--config` when given).
fn findings(model: &Path, config: Option<&str>) -> BTreeSet<(String, String, String)> {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_syscribe"));
    cmd.arg("-m").arg(model).args(["validate", "--json"]);
    if let Some(c) = config {
        cmd.args(["--config", c]);
    }
    let out = cmd.output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("validate --json: {e}: {}", String::from_utf8_lossy(&out.stdout)));
    let root = model.canonicalize().unwrap();
    v.as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let p = PathBuf::from(f["file"].as_str().unwrap());
            let p = if p.is_absolute() { p } else { model.join(p) };
            let p = p.canonicalize().unwrap_or(p);
            let rel = p.strip_prefix(&root).map(|r| r.display().to_string()).unwrap_or_else(|_| p.display().to_string());
            (f["code"].as_str().unwrap().to_string(), rel, f["severity"].as_str().unwrap_or("").to_string())
        })
        .collect()
}

/// Apply `action` to a copy of `model`; assert `code` on `file` is gone and nothing is new. Returns the copy.
fn holds(model: &Path, action: &Value, code: Option<&str>, file: &str, config: Option<&str>) -> PathBuf {
    check(model, action, code, file, config, false)
}

/// [`holds`] for the draft TestCase: `code` may remain on `file` (until the draft is activated).
fn holds_draft(model: &Path, action: &Value, code: &str, file: &str) -> PathBuf {
    check(model, action, Some(code), file, None, true)
}

/// The findings applying `action` adds: `(code, file)`. An Information-level finding is never new (GH #384).
fn added(model: &Path, action: &Value, config: Option<&str>) -> (PathBuf, BTreeSet<(String, String, String)>, Vec<(String, String)>) {
    let before = findings(model, config);
    let (copy, created) = applied(model, action);
    let after = findings(&copy, config);
    let pairs: BTreeSet<(String, String)> = before.iter().map(|(c, f, _)| (c.clone(), f.clone())).collect();
    let new: Vec<(String, String)> = after
        .iter()
        .filter(|(c, f, sev)| sev != "info" && !pairs.contains(&(c.clone(), f.clone())) && !(created.contains(f) && sev == "warning" && ["W005", "W104", "W007"].contains(&c.as_str())))
        .map(|(c, f, _)| (c.clone(), f.clone()))
        .collect();
    (copy, before, new)
}

fn check(model: &Path, action: &Value, code: Option<&str>, file: &str, config: Option<&str>, may_remain: bool) -> PathBuf {
    let (copy, before, new) = added(model, action, config);
    if let Some(code) = code {
        assert!(before.iter().any(|(c, f, _)| c == code && f == file), "{code} on {file} before: {before:?}");
        if !may_remain {
            let after = findings(&copy, config);
            assert!(!after.iter().any(|(c, f, _)| c == code && f == file), "{code} on {file} is gone after {}: {after:?}", action["title"]);
        }
    }
    assert!(new.is_empty(), "{} adds {new:?}", action["title"]);
    copy
}

fn write(model: &Path, rel: &str, text: &str) -> PathBuf {
    let p = model.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, text).unwrap();
    p
}

fn snapshot(model: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(d: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        let mut es: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
        es.sort();
        for p in es {
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    let mut v = Vec::new();
    walk(model, &mut v);
    v
}

/// True when a line of `text` that is not a YAML comment keeps a `-PREFIX-` placeholder.
fn keeps_placeholder(text: &str) -> bool {
    text.lines().any(|l| !l.trim_start().starts_with('#') && l.contains("PREFIX"))
}

fn created_text(action: &Value) -> (String, String) {
    let ops = action["edit"]["documentChanges"].as_array().unwrap();
    let create = ops.iter().find(|o| o["kind"] == "create").expect("a CreateFile");
    let uri = create["uri"].as_str().unwrap().to_string();
    let text = ops.iter().find(|o| o["textDocument"]["uri"] == uri.as_str()).unwrap()["edits"][0]["newText"].as_str().unwrap().to_string();
    (uri, text)
}

// ---- TC-TRS-LSP-032: W002 / W305 — Create draft TestCase--------------------------------------------

#[test]
fn w002_creates_a_draft_test_case_with_the_next_free_id() {
    let model = fixture_copy();
    let req = model.join("Requirements/REQ-FX-003.md");
    let before = snapshot(&model);
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &req);
    let a = find(&all, |t| t.starts_with("Create draft TestCase"));
    assert_eq!(a["title"], "Create draft TestCase TC-FX-002 (L1) verifying REQ-FX-003: new file Verification/TC-FX-002.md; activate it when written", "{a:#}");
    assert_eq!(a["kind"], "quickfix");
    assert_eq!(a["isPreferred"], true);
    let (uri, text) = created_text(a);
    assert!(uri.ends_with("/Verification/TC-FX-002.md"), "{uri}");
    assert!(text.contains("\nid: TC-FX-002\n") && text.contains("\nverifies:\n  - REQ-FX-003\n") && text.contains("\ntestLevel: L1\n"), "{text}");
    assert!(text.contains("\nstatus: draft\n"), "a draft until its scenario is written: {text}");
    assert!(text.contains("Feature: Unverified fixture requirement") && text.contains("  Scenario: REQ-FX-003 is met\n    Given <precondition>"), "the scaffold-gherkin stub: {text}");
    assert!(!keeps_placeholder(&text), "{text}");
    // Offered although its W002 stays: the draft adds nothing else.
    holds_draft(&model, a, "W002", "Requirements/REQ-FX-003.md");
    // Activated, the written test case clears the finding.
    let (copy, _) = applied(&model, a);
    let tc = copy.join("Verification/TC-FX-002.md");
    std::fs::write(&tc, std::fs::read_to_string(&tc).unwrap().replace("\nstatus: draft\n", "\nstatus: active\n")).unwrap();
    assert!(!findings(&copy, None).iter().any(|(c, f, _)| c == "W002" && f == "Requirements/REQ-FX-003.md"));
    // W305: a parent gets an integration-level test.
    let parent = model.join("Requirements/REQ-FXPARENT-001.md");
    let all = actions(&mut lsp, &parent);
    let a = find(&all, |t| t.starts_with("Create draft TestCase"));
    assert!(a["title"].as_str().unwrap().contains("(L4)"), "{a:#}");
    holds_draft(&model, a, "W305", "Requirements/REQ-FXPARENT-001.md");
    lsp.shutdown();
    assert_eq!(before, snapshot(&model), "the server writes nothing");
}

#[test]
fn created_ids_skip_live_reservations_and_follow_ids_prefixes() {
    let model = fixture_copy();
    // Another agent holds TC-FX-002: the action skips it, and reserves nothing itself.
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&model).args(["next-id", "TC-FX", "--reserve", "--by", "other"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "TC-FX-002");
    // A Requirement under a configured `[ids.prefixes]` prefix (the fixture allows FXREQ).
    write(&model, "Requirements/FXREQ-SCHED-001.md", "---\ntype: Requirement\nid: FXREQ-SCHED-001\nname: \"Prefixed\"\nstatus: approved\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FXPARENT-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe fixture system shall accept a configured id prefix.\n");
    let reserved = |m: &Path| Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(m).args(["next-id", "--list-reserved", "--json"]).output().unwrap().stdout;
    let reservations = reserved(&model);
    let mut lsp = start(&model, caps(), json!({}));
    let a = find(&actions(&mut lsp, &model.join("Requirements/REQ-FX-003.md")), |t| t.starts_with("Create draft TestCase")).clone();
    assert!(a["title"].as_str().unwrap().starts_with("Create draft TestCase TC-FX-003 "), "{a:#}");
    let b = find(&actions(&mut lsp, &model.join("Requirements/FXREQ-SCHED-001.md")), |t| t.starts_with("Create draft TestCase")).clone();
    assert!(b["title"].as_str().unwrap().starts_with("Create draft TestCase TC-SCHED-001 "), "{b:#}");
    lsp.shutdown();
    assert_eq!(reservations, reserved(&model), "the server reserves nothing");
    holds_draft(&model, &a, "W002", "Requirements/REQ-FX-003.md");
    holds_draft(&model, &b, "W002", "Requirements/FXREQ-SCHED-001.md");
}

#[test]
fn a_client_that_cannot_create_files_gets_no_file_creating_action() {
    let model = fixture_copy();
    let mut lsp = start(&model, json!({}), json!({}));
    let all = actions(&mut lsp, &model.join("Requirements/REQ-FX-003.md"));
    lsp.shutdown();
    for a in &all {
        let ops = a["edit"]["documentChanges"].as_array().cloned().unwrap_or_default();
        assert!(!ops.iter().any(|o| o["kind"] == "create" || o["kind"] == "rename"), "{a:#}");
        assert!(!a["title"].as_str().unwrap().starts_with("Create"), "{a:#}");
    }
    // The edits that need no new file are still offered.
    assert!(titles(&all).iter().any(|t| t.starts_with("Add `satisfies: REQ-FX-003`")), "{:#?}", titles(&all));
}

// ---- TC-TRS-LSP-033: W300 — Add satisfies ---------------------------------------------------------

#[test]
fn w300_adds_satisfies_to_a_compatible_architecture_element() {
    let model = fixture_copy();
    // A hardware element may not satisfy a software requirement (E313): never a candidate.
    write(&model, "Parts/Board.md", "---\ntype: PartDef\nname: Board\ndomain: hardware\n---\n\nA board.\n");
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &model.join("Requirements/REQ-FX-003.md"));
    lsp.shutdown();
    let sat: Vec<&Value> = all.iter().filter(|a| a["title"].as_str().unwrap().starts_with("Add `satisfies:")).collect();
    assert!(!sat.is_empty() && sat.len() <= 3, "{:#?}", titles(&all));
    assert!(!titles(&all).iter().any(|t| t.contains("Parts::Board")), "{:#?}", titles(&all));
    let a = find(&all, |t| t.starts_with("Add `satisfies: REQ-FX-003` to Parts::Base (PartDef)"));
    assert_eq!(a["title"], "Add `satisfies: REQ-FX-003` to Parts::Base (PartDef): edits Parts/Base.md");
    holds(&model, a, Some("W300"), "Requirements/REQ-FX-003.md", None);
}

// ---- TC-TRS-LSP-034: W005 — Set derivedFrom -------------------------------------------------------

#[test]
fn w005_sets_a_parent_with_the_breakdown_adr() {
    let model = fixture_copy();
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &model.join("Requirements/REQ-FX-003.md"));
    lsp.shutdown();
    let parents: Vec<&Value> = all.iter().filter(|a| a["title"].as_str().unwrap().starts_with("Set derivedFrom:")).collect();
    assert!(!parents.is_empty() && parents.len() <= 3, "{:#?}", titles(&all));
    // The children of REQ-FXPARENT-001 name ADR-FX-001: so does the new one.
    let a = find(&all, |t| t.starts_with("Set derivedFrom: REQ-FXPARENT-001"));
    assert_eq!(a["title"], "Set derivedFrom: REQ-FXPARENT-001 (Decomposed parent requirement) and breakdownAdr: Decisions::ADR-FX-001");
    for p in &parents {
        holds(&model, p, Some("W005"), "Requirements/REQ-FX-003.md", None);
    }
}

// ---- TC-TRS-LSP-035: E310 — Create ADR ------------------------------------------------------------

#[test]
fn e310_also_offers_a_new_proposed_adr() {
    let model = fixture_copy();
    let path = write(&model, "Requirements/REQ-FXLSP-310.md", "---\ntype: Requirement\nid: REQ-FXLSP-310\nname: \"E310\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\n---\n\nThe fixture system shall need a breakdown ADR.\n");
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &path);
    lsp.shutdown();
    assert!(titles(&all).iter().any(|t| t.starts_with("Set breakdownAdr: Decisions::ADR-FX-001")), "the existing action stays: {:#?}", titles(&all));
    let a = find(&all, |t| t.starts_with("Create proposed ADR"));
    assert_eq!(a["title"], "Create proposed ADR ADR-FX-002 (Decisions/ADR-FX-002.md) and set breakdownAdr: ADR-FX-002");
    let (_, text) = created_text(a);
    assert!(text.contains("\nstatus: proposed\n") && text.contains("name: \"Breakdown of REQ-FX-001\""), "{text}");
    holds(&model, a, Some("E310"), "Requirements/REQ-FXLSP-310.md", None);
}

// ---- TC-TRS-LSP-036: unresolved references --------------------------------------------------------

#[test]
fn an_unresolved_reference_gets_did_you_mean_and_create() {
    let model = fixture_copy();
    let tc = write(&model, "Verification/TC-FX-009.md", "---\ntype: TestCase\nid: TC-FX-009\nname: \"Typo\"\nstatus: draft\ntestLevel: L1\nverifies:\n  - REQ-FX-0003\n---\n\n```gherkin\nFeature: x\n  Scenario: y\n    Given a\n```\n");
    let part = write(&model, "Parts/Der2.md", "---\ntype: PartDef\nname: Der2\nsupertype: Parts::Bse\n---\n\nA part.\n");
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &tc);
    let a = find(&all, |t| t.starts_with("Did you mean 'REQ-FX-003'?"));
    assert_eq!(a["isPreferred"], true);
    holds(&model, a, Some("E102"), "Verification/TC-FX-009.md", None);
    let c = find(&all, |t| t.starts_with("Create Requirement 'REQ-FX-0003'"));
    assert_eq!(c["title"], "Create Requirement 'REQ-FX-0003': new file Requirements/REQ-FX-0003.md");
    let (_, text) = created_text(c);
    assert!(text.contains("\nid: REQ-FX-0003\n") && !keeps_placeholder(&text), "{text}");
    holds(&model, c, Some("E102"), "Verification/TC-FX-009.md", None);
    let all = actions(&mut lsp, &part);
    let a = find(&all, |t| t.starts_with("Did you mean 'Parts::Base'?"));
    holds(&model, a, Some("E110"), "Parts/Der2.md", None);
    let c = find(&all, |t| t.starts_with("Create PartDef 'Parts::Bse'"));
    assert_eq!(c["title"], "Create PartDef 'Parts::Bse': new file Parts/Bse.md");
    holds(&model, c, Some("E110"), "Parts/Der2.md", None);
    lsp.shutdown();
}

#[test]
fn no_action_without_a_sensible_candidate() {
    let model = fixture_copy();
    // Nothing is near `Nowhere::AtAll`, and an allocation target is never guessed into existence.
    let p = write(&model, "Parts/Alloc.md", "---\ntype: PartDef\nname: Alloc\nallocatedTo: [Nowhere::AtAll]\n---\n\nA part.\n");
    // Nothing is near REQ-QQQQ-999 either: no "Did you mean", only the creation of what is named.
    let tc = write(&model, "Verification/TC-FX-008.md", "---\ntype: TestCase\nid: TC-FX-008\nname: \"Far\"\nstatus: draft\ntestLevel: L1\nverifies: [REQ-QQQQ-999]\n---\n\n```gherkin\nFeature: x\n  Scenario: y\n    Given a\n```\n");
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &p);
    assert!(all.is_empty(), "{:#?}", titles(&all));
    let all = actions(&mut lsp, &tc);
    assert_eq!(titles(&all), ["Create Requirement 'REQ-QQQQ-999': new file Requirements/REQ-QQQQ-999.md"]);
    lsp.shutdown();
}

#[test]
fn with_a_configuration_selected_candidates_come_from_the_projection() {
    let model = fixture_copy();
    // An orphan whose id prefix is that of the gated-off satellite requirement: in the whole model that
    // requirement is the likeliest parent; CONF-FX-001 does not select the satellite link.
    let orphan = write(&model, "Requirements/REQ-FXSAT-005.md", "---\ntype: Requirement\nid: REQ-FXSAT-005\nname: \"Satellite orphan\"\nstatus: draft\nreqDomain: software\nreqClass: system\n---\n\nThe fixture system shall need a parent.\n");
    let mut whole = start(&model, caps(), json!({}));
    let all = actions(&mut whole, &orphan);
    whole.shutdown();
    assert!(titles(&all).iter().any(|t| t.starts_with("Set derivedFrom: REQ-FXSAT-001")), "{:#?}", titles(&all));
    let mut lsp = start(&model, caps(), json!({"configuration": "CONF-FX-001"}));
    let all = actions(&mut lsp, &orphan);
    lsp.shutdown();
    assert!(!titles(&all).iter().any(|t| t.contains("REQ-FXSAT-001")), "{:#?}", titles(&all));
    // Each holds in the projection, as its diagnostics show it.
    let a = find(&all, |t| t.starts_with("Set derivedFrom:"));
    holds(&model, a, Some("W005"), "Requirements/REQ-FXSAT-005.md", Some("CONF-FX-001"));
}

// ---- TC-TRS-LSP-037: id pattern -------------------------------------------------------------------

#[test]
fn a_malformed_id_is_changed_with_its_references_and_file_name() {
    let model = fixture_copy();
    let req = write(&model, "Requirements/REQ-FX-12.md", "---\ntype: Requirement\nid: REQ-FX-12\nname: \"Short number\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe fixture system shall pad the number.\n");
    write(&model, "Verification/TC-FX-012.md", "---\ntype: TestCase\nid: TC-FX-012\nname: \"Refers\"\nstatus: draft\ntestLevel: L1\nverifies: [REQ-FX-12]\n---\n\n```gherkin\nFeature: x\n  Scenario: y\n    Given a\n```\n");
    let taken = write(&model, "Requirements/fx-one.md", "---\ntype: Requirement\nid: req_fx_1\nname: \"Taken number\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe fixture system shall get a free number.\n");
    let prefixed = write(&model, "Requirements/fx-sched.md", "---\ntype: Requirement\nid: fxreq_sched_7\nname: \"Configured prefix\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe fixture system shall keep its configured prefix.\n");
    let mut lsp = start(&model, caps(), json!({}));
    let a = find(&actions(&mut lsp, &req), |t| t.starts_with("Change id to")).clone();
    assert_eq!(a["title"], "Change id to REQ-FX-012 and in 1 referencing file, renaming the file to REQ-FX-012.md");
    let copy = holds(&model, &a, Some("E006"), "Requirements/REQ-FX-12.md", None);
    assert!(copy.join("Requirements/REQ-FX-012.md").exists() && std::fs::read_to_string(copy.join("Verification/TC-FX-012.md")).unwrap().contains("verifies: [REQ-FX-012]"));
    // REQ-FX-001 is taken: the next free number of the prefix.
    let b = find(&actions(&mut lsp, &taken), |t| t.starts_with("Change id to")).clone();
    assert_eq!(b["title"], "Change id to REQ-FX-013");
    holds(&model, &b, Some("E006"), "Requirements/fx-one.md", None);
    // `[ids.prefixes]` Requirement = ["FXREQ"]: the configured prefix is kept.
    let c = find(&actions(&mut lsp, &prefixed), |t| t.starts_with("Change id to")).clone();
    assert_eq!(c["title"], "Change id to FXREQ-SCHED-007");
    holds(&model, &c, Some("E006"), "Requirements/fx-sched.md", None);
    lsp.shutdown();
}

// ---- TC-TRS-LSP-038: status -----------------------------------------------------------------------

#[test]
fn a_status_outside_the_vocabulary_is_set_to_the_nearest() {
    let model = fixture_copy();
    let req = write(&model, "Requirements/REQ-FX-020.md", "---\ntype: Requirement\nid: REQ-FX-020\nname: \"Typo status\"\nstatus: drfat\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe fixture system shall have a valid status.\n");
    let adr = write(&model, "Decisions/ADR-FX-002.md", "---\ntype: ADR\nid: ADR-FX-002\nname: \"Typo\"\nstatus: acepted\n---\n\n## Context\n\nx\n");
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &req);
    let a = find(&all, |t| t == "Set status to `draft` (was `drfat`)");
    assert_eq!(a["isPreferred"], true);
    holds(&model, a, Some("E007"), "Requirements/REQ-FX-020.md", None);
    let a = find(&actions(&mut lsp, &adr), |t| t.starts_with("Set status to `accepted`")).clone();
    holds(&model, &a, Some("E304"), "Decisions/ADR-FX-002.md", None);
    lsp.shutdown();
}

// ---- TC-TRS-LSP-031: W001 -------------------------------------------------------------------------

#[test]
fn w001_rephrases_a_single_sentence_and_only_explains_otherwise() {
    let model = fixture_copy();
    let one = write(&model, "Requirements/REQ-FX-021.md", "---\ntype: Requirement\nid: REQ-FX-021\nname: \"No shall\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe controller responds within 10 ms.\n");
    let two = write(&model, "Requirements/REQ-FX-022.md", "---\ntype: Requirement\nid: REQ-FX-022\nname: \"Two sentences\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe controller responds within 10 ms. It logs the delay.\n");
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &one);
    let a = find(&all, |t| t.starts_with("Rephrase with"));
    assert_eq!(a["title"], "Rephrase with \"shall\": \"The controller shall respond within 10 ms.\"");
    assert_eq!(a["isPreferred"], true);
    holds(&model, a, Some("W001"), "Requirements/REQ-FX-021.md", None);
    let all = actions(&mut lsp, &two);
    let d = find(&all, |t| t.starts_with("Rephrase with"));
    assert!(d["edit"].is_null() && d["disabled"]["reason"].as_str().unwrap().contains("shall <verb>"), "{d:#}");
    lsp.shutdown();
    // A client that cannot show a disabled action gets none.
    let mut lsp = start(&model, json!({}), json!({}));
    assert!(!titles(&actions(&mut lsp, &two)).iter().any(|t| t.starts_with("Rephrase")));
    lsp.shutdown();
}

// ---- TC-TRS-LSP-039: Create child requirement -----------------------------------------------------

#[test]
fn create_child_requirement_is_a_refactor_that_names_what_it_raises() {
    let model = fixture_copy();
    let parent = model.join("Requirements/REQ-FX-001.md");
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &parent);
    let a = find(&all, |t| t.starts_with("Create child requirement"));
    assert_eq!(a["kind"], "refactor.extract");
    assert_eq!(a["title"], "Create child requirement REQ-FX-004 (derivedFrom: REQ-FX-001, breakdownAdr: ADR-FX-001): new file Requirements/REQ-FX-004.md");
    let (_, text) = created_text(a);
    assert!(text.contains("\nderivedFrom: [REQ-FX-001]\n") && text.contains("\nbreakdownAdr: ADR-FX-001\n") && !keeps_placeholder(&text), "{text}");
    holds(&model, a, None, "Requirements/REQ-FX-001.md", None);
    // `context.only` narrows the kinds: a refactor request gets the refactor, a source request nothing.
    let r = lsp.code_action_only(&parent, 0, 3, json!(["refactor"]));
    assert_eq!(titles(r.as_array().unwrap()).len(), 1, "{r:#}");
    let s = lsp.code_action_only(&parent, 0, 3, json!(["source"]));
    assert!(s.as_array().unwrap().is_empty(), "{s:#}");
    // An approved leaf with no test: as a parent it will need an integration-level test. The refactor
    // is still offered, and its title says so.
    let leaf = model.join("Requirements/REQ-FX-003.md");
    let all = actions(&mut lsp, &leaf);
    let a = find(&all, |t| t.starts_with("Create child requirement"));
    let title = a["title"].as_str().unwrap();
    assert!(title.ends_with("; the parent will need an integration-level test (W305)"), "{title}");
    let (_, _, new) = added(&model, a, None);
    assert!(new.contains(&("W305".to_string(), "Requirements/REQ-FX-003.md".to_string())), "{new:?}");
    names_what_it_raises(a, &new, "Requirements/REQ-FX-003.md");
    lsp.shutdown();
}

/// Every finding the child refactor adds is named in its title.
fn names_what_it_raises(action: &Value, new: &[(String, String)], file: &str) {
    let title = action["title"].as_str().unwrap();
    for (c, f) in new {
        let named = title.contains(&format!("({c})")) || title.contains(&format!("{c} on {}", if f == file { "the parent" } else { f.as_str() }));
        assert!(named, "{title} does not name {c} on {f}");
    }
}

// ---- TC-TRS-LSP-030: every action holds -----------------------------------------------------------

/// Every action offered on every file of the fixture (and on a few broken ones) holds when applied.
#[test]
fn every_offered_action_removes_its_finding_and_adds_none() {
    let model = fixture_copy();
    write(&model, "Requirements/REQ-FXLSP-310.md", "---\ntype: Requirement\nid: REQ-FXLSP-310\nname: \"E310\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\n---\n\nThe fixture system needs an ADR.\n");
    let before = snapshot(&model);
    let mut lsp = start(&model, caps(), json!({}));
    let mut files: Vec<PathBuf> = Vec::new();
    for d in ["Requirements", "Verification", "Parts", "Decisions"] {
        for e in std::fs::read_dir(model.join(d)).unwrap() {
            files.push(e.unwrap().path());
        }
    }
    files.sort();
    let mut n = 0;
    for f in &files {
        for a in actions(&mut lsp, f) {
            if a["edit"].is_null() || a["command"].is_object() {
                continue;
            }
            let rel = f.strip_prefix(&model).unwrap().display().to_string();
            let code = a["data"]["code"].as_str().map(String::from);
            let title = a["title"].as_str().unwrap();
            if title.starts_with("Create draft TestCase") {
                holds_draft(&model, &a, code.as_deref().unwrap(), &rel);
            } else if title.starts_with("Create child requirement") {
                let (_, _, new) = added(&model, &a, None);
                names_what_it_raises(&a, &new, &rel);
            } else {
                holds(&model, &a, code.as_deref(), &rel, None);
            }
            n += 1;
        }
    }
    lsp.shutdown();
    assert!(n >= 8, "{n} actions checked");
    assert_eq!(before, snapshot(&model), "the server writes nothing");
}

// ---- TC-TRS-LSP-030: lazy verification through codeAction/resolve ---------------------------------

/// A requirement whose status is a typo: "Set status to `approved`" answers E007 but makes it an
/// approved leaf with no test and no satisfying element (W002, W300), so it fails its check.
const TYPO_APPROVED: &str = "---\ntype: Requirement\nid: REQ-FX-030\nname: \"Typo approved\"\nstatus: aproved\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe fixture system shall resolve lazily.\n";

fn resolve(lsp: &mut Lsp, action: &Value) -> Value {
    lsp.custom_request("codeAction/resolve", action.clone())
}

#[test]
fn a_resolving_client_gets_the_candidates_at_once_and_each_is_checked_on_resolve() {
    let model = fixture_copy();
    let typo = write(&model, "Requirements/REQ-FX-030.md", TYPO_APPROVED);
    let req = model.join("Requirements/REQ-FX-003.md");
    let before = snapshot(&model);
    // The eager list, for comparison: checked, with edits.
    let mut eager = start(&model, caps(), json!({}));
    let eager_req = actions(&mut eager, &req);
    let eager_typo = actions(&mut eager, &typo);
    eager.shutdown();
    assert!(eager_req.iter().all(|a| a["edit"].is_object()), "{:#?}", titles(&eager_req));
    assert!(!titles(&eager_typo).iter().any(|t| t.starts_with("Set status to `approved`")), "eager withholds the failing fix: {:#?}", titles(&eager_typo));

    let mut lsp = Lsp::start(&model);
    let init = lsp.initialize_with(lazy_caps(true), json!({}));
    assert_eq!(init["capabilities"]["codeActionProvider"]["resolveProvider"], true, "{init:#}");
    // The list: every candidate, no edit, `data` naming it; a superset of the checked eager list.
    let lazy_req = actions(&mut lsp, &req);
    for a in &lazy_req {
        assert!(a["edit"].is_null(), "no edit before resolve: {a:#}");
        if a["disabled"].is_null() {
            assert!(a["data"]["syscribeFix"]["title"].is_string(), "{a:#}");
        }
    }
    let lazy_titles: BTreeSet<String> = titles(&lazy_req).into_iter().collect();
    for t in titles(&eager_req) {
        assert!(lazy_titles.contains(&t), "{t} missing from {lazy_titles:#?}");
    }
    // The child refactor is checked while listing: its title already names what it raises.
    let c = find(&lazy_req, |t| t.starts_with("Create child requirement")).clone();
    assert!(c["title"].as_str().unwrap().ends_with("; the parent will need an integration-level test (W305)"), "{c:#}");
    assert_eq!(c["title"], find(&eager_req, |t| t.starts_with("Create child requirement"))["title"]);
    let rc = resolve(&mut lsp, &c);
    assert!(rc["edit"].is_object() && rc["disabled"].is_null(), "{rc:#}");
    // A resolve returns the checked edit, the same one the eager path sends.
    let a = find(&lazy_req, |t| t.starts_with("Create draft TestCase")).clone();
    let r = resolve(&mut lsp, &a);
    assert_eq!(r["title"], a["title"]);
    assert!(r["edit"].is_object() && r["disabled"].is_null(), "{r:#}");
    assert_eq!(r["edit"], find(&eager_req, |t| t.starts_with("Create draft TestCase"))["edit"]);
    holds_draft(&model, &r, "W002", "Requirements/REQ-FX-003.md");
    let s = resolve(&mut lsp, find(&lazy_req, |t| t.starts_with("Add `satisfies: REQ-FX-003` to Parts::Base")));
    holds(&model, &s, Some("W300"), "Requirements/REQ-FX-003.md", None);
    // A candidate that fails its check comes back with no edit and the reason, disabled.
    let lazy_typo = actions(&mut lsp, &typo);
    let f = find(&lazy_typo, |t| t.starts_with("Set status to `approved`")).clone();
    let r = resolve(&mut lsp, &f);
    assert!(r["edit"].is_null(), "{r:#}");
    let reason = r["disabled"]["reason"].as_str().unwrap_or_else(|| panic!("{r:#}"));
    assert!(reason.contains("raises") && reason.contains("W002"), "{reason}");
    // A candidate the model no longer offers (its id is now taken) fails the same way.
    write(&model, "Verification/TC-FX-002.md", "---\ntype: TestCase\nid: TC-FX-002\nname: \"Taken\"\nstatus: draft\ntestLevel: L1\nverifies: [REQ-FX-001]\n---\n\n```gherkin\nFeature: x\n  Scenario: y\n    Given a\n```\n");
    lsp.did_change_watched_files(&model.join("Verification/TC-FX-002.md"), 1);
    let r = (0..50)
        .map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            resolve(&mut lsp, &a)
        })
        .find(|r| r["edit"].is_null())
        .expect("the stale candidate is refused once the change is seen");
    assert!(r["disabled"]["reason"].as_str().unwrap().contains("changed"), "{r:#}");
    lsp.shutdown();
    std::fs::remove_file(model.join("Verification/TC-FX-002.md")).unwrap();
    assert_eq!(before, snapshot(&model), "the server writes nothing");
}

#[test]
fn a_failed_resolve_without_disabled_support_is_explained_in_a_message() {
    let model = fixture_copy();
    let typo = write(&model, "Requirements/REQ-FX-030.md", TYPO_APPROVED);
    let mut lsp = start(&model, lazy_caps(false), json!({}));
    let all = actions(&mut lsp, &typo);
    let f = find(&all, |t| t.starts_with("Set status to `approved`")).clone();
    let r = resolve(&mut lsp, &f);
    assert!(r["edit"].is_null() && r["disabled"].is_null(), "{r:#}");
    let msg = (0..10).map(|_| lsp.wait_for_notification("window/showMessage")).find(|m| m["message"].as_str().is_some_and(|s| s.contains("not applied"))).unwrap();
    assert_eq!(msg["type"], 2, "a warning: {msg:#}");
    assert!(msg["message"].as_str().unwrap().contains("W002"), "{msg:#}");
    lsp.shutdown();
}

#[test]
fn a_client_without_resolve_support_keeps_the_eager_checked_list() {
    let model = fixture_copy();
    let typo = write(&model, "Requirements/REQ-FX-030.md", TYPO_APPROVED);
    // `resolveSupport` without `edit` is not enough.
    let mut lsp = start(
        &model,
        json!({
            "workspace": {"workspaceEdit": {"documentChanges": true, "resourceOperations": ["create", "rename"]}},
            "textDocument": {"codeAction": {"disabledSupport": true, "resolveSupport": {"properties": ["command"]}}}
        }),
        json!({}),
    );
    let all = actions(&mut lsp, &model.join("Requirements/REQ-FX-003.md"));
    assert!(!all.is_empty() && all.iter().all(|a| a["edit"].is_object() && a["data"]["syscribeFix"].is_null()), "{all:#?}");
    let all = actions(&mut lsp, &typo);
    assert!(!titles(&all).iter().any(|t| t.starts_with("Set status to `approved`")), "{:#?}", titles(&all));
    lsp.shutdown();
}

// ---- TC-TRS-LSP-030: Information-level findings never withhold a fix (GH #384) --------------------

/// A TestCase whose status is a typo and whose `sourceFile` does not exist yet: "Set status to
/// `approved`" answers the status finding and makes it a planned TestCase, which raises the
/// Information-level `I010` (planned, source not present yet). An `I…` finding is never new, so the fix
/// is offered, and its title names nothing.
#[test]
fn an_information_finding_a_fix_adds_does_not_withhold_it() {
    let model = fixture_copy();
    let tc = write(
        &model,
        "Verification/TC-FX-090.md",
        "---\ntype: TestCase\nid: TC-FX-090\nname: \"Planned test\"\nstatus: aproved\ntestLevel: L2\nverifies:\n  - REQ-FX-001\nsourceFile: tests/not_written_yet.rs\n---\n\n```gherkin\nFeature: Planned\n  Scenario: planned\n    Given the fixture model\n    Then REQ-FX-001 is checked\n```\n",
    );
    let mut lsp = start(&model, caps(), json!({}));
    let all = actions(&mut lsp, &tc);
    let a = find(&all, |t| t == "Set status to `approved` (was `aproved`)");
    assert!(a["disabled"].is_null() && !a["edit"].is_null(), "{a:#}");
    let code = a["data"]["code"].as_str().unwrap().to_string();
    let copy = holds(&model, a, Some(&code), "Verification/TC-FX-090.md", None);
    let i010 = ("I010".to_string(), "Verification/TC-FX-090.md".to_string(), "info".to_string());
    assert!(!findings(&model, None).contains(&i010), "no I010 before");
    assert!(findings(&copy, None).contains(&i010), "applied, it raises the I010");
    lsp.shutdown();
}
