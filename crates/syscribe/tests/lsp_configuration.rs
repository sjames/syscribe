//! Integration tests for `syscribe lsp` configuration (variant) awareness (GH #383).
//! Realises TC-TRS-LSP-025 (selecting a configuration, at initialize and live), TC-TRS-LSP-026
//! (projected diagnostics, over the overlay of unsaved buffers), TC-TRS-LSP-027 (the inactive
//! hint), TC-TRS-LSP-028 (hover and code lens) and TC-TRS-LSP-029 (`syscribe.validateAllConfigurations`).

mod common;
use common::*;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(20);
const CONF: &str = "CONF-FX-001";
/// `appliesWhen: Features::Link::Sat`, gated off by CONF-FX-001 (the LoRa variant).
const SAT: &str = "Requirements/REQ-FXSAT-001.md";
/// Not gated: active in every variant.
const BASE: &str = "Requirements/REQ-FX-001.md";
const HINT: &str = "not active in CONF-FX-001: `appliesWhen: Features::Link::Sat`";

fn codes(params: &Value) -> Vec<String> {
    params["diagnostics"].as_array().map(|a| a.iter().filter_map(|d| d["code"].as_str().map(String::from)).collect()).unwrap_or_default()
}

fn has(code: &'static str) -> impl Fn(&Value) -> bool {
    move |p| codes(p).iter().any(|c| c == code)
}

/// The publish is the inactive hint alone.
fn is_hint(p: &Value) -> bool {
    let d = p["diagnostics"].as_array().cloned().unwrap_or_default();
    d.len() == 1 && d[0]["message"] == HINT
}

fn start(options: Value, open: &[&str]) -> (Lsp, PathBuf) {
    let model = fixture_copy();
    let mut lsp = Lsp::start(&model);
    lsp.initialize_with_options(options);
    for rel in open {
        let p = model.join(rel);
        lsp.did_open(&p, "markdown", &std::fs::read_to_string(&p).unwrap());
        lsp.wait_for_diagnostics(&p, WAIT, |_| true).expect("diagnostics on open");
    }
    (lsp, model)
}

fn hover_text(h: &Value) -> String {
    h["contents"]["value"].as_str().unwrap_or_default().to_string()
}

// ---- TC-TRS-LSP-027: the inactive hint ----------------------------------------------------------

#[test]
fn with_a_configuration_selected_a_gated_off_element_gets_the_inactive_hint_and_none_of_its_findings() {
    let (mut lsp, model) = start(json!({"configuration": CONF, "validateDebounceMs": 30}), &[]);
    let path = model.join(SAT);
    let text = std::fs::read_to_string(&path).unwrap();
    lsp.did_open(&path, "markdown", &text);
    let p = lsp.wait_for_diagnostics(&path, WAIT, |_| true).expect("diagnostics on open");
    assert!(is_hint(&p), "the hint alone, not W005 of the whole model: {p}");
    let d = &p["diagnostics"][0];
    assert_eq!(d["severity"], 3, "informational: {d}");
    assert_eq!(d["tags"], json!([1]), "DiagnosticTag.Unnecessary, so editors grey the document: {d}");
    assert_eq!(d["source"], "syscribe");
    assert_eq!(d["range"]["start"], json!({"line": 0, "character": 0}));
    assert_eq!(d["range"]["end"]["line"], text.lines().count(), "the whole document");
    // An active element keeps findings (the projected ones).
    let base = model.join(BASE);
    lsp.did_open(&base, "markdown", &std::fs::read_to_string(&base).unwrap());
    let b = lsp.wait_for_diagnostics(&base, WAIT, |_| true).unwrap();
    assert!(!b["diagnostics"].as_array().unwrap().iter().any(|d| d["tags"].is_array()), "{b}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-025: selecting a configuration, live --------------------------------------------

#[test]
fn changing_the_configuration_setting_republishes_diagnostics_without_restarting() {
    let (mut lsp, model) = start(json!({"validateDebounceMs": 30}), &[SAT, BASE]);
    let sat = model.join(SAT);
    let base = model.join(BASE);

    lsp.did_change_configuration(json!({"syscribe": {"configuration": CONF}}));
    assert!(lsp.wait_for_diagnostics(&sat, WAIT, is_hint).is_some(), "the hint after selecting the LoRa variant");
    assert!(lsp.wait_for_diagnostics(&base, WAIT, |_| true).is_some(), "every open document is republished");

    // The top-level shape is read too; an empty value is the whole model again.
    lsp.did_change_configuration(json!({"configuration": ""}));
    let back = lsp.wait_for_diagnostics(&sat, WAIT, |p| !is_hint(p)).expect("republished for the whole model");
    assert!(has("W005")(&back), "the whole-model finding is back: {back}");
    assert!(lsp.is_alive());
    lsp.shutdown();
}

#[test]
fn an_unknown_configuration_is_reported_and_the_whole_model_is_shown() {
    let model = fixture_copy();
    let mut lsp = Lsp::start(&model);
    lsp.initialize_with_options(json!({"syscribe": {"configuration": "CONF-FX-NOPE"}}));
    let msg = lsp.wait_for_notification("window/showMessage");
    assert_eq!(msg["type"], 2, "a warning: {msg}");
    assert!(msg["message"].as_str().unwrap().contains("CONF-FX-NOPE"), "{msg}");
    let sat = model.join(SAT);
    lsp.did_open(&sat, "markdown", &std::fs::read_to_string(&sat).unwrap());
    let p = lsp.wait_for_diagnostics(&sat, WAIT, |_| true).unwrap();
    assert!(has("W005")(&p) && !is_hint(&p), "{p}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-026: projected diagnostics, over unsaved buffers ---------------------------------

/// `validate --config CONF-FX-001 --json` codes of the file `rel`.
fn projected_codes(model: &Path, rel: &str) -> Vec<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(["validate", "--config", CONF, "--json"]).output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).expect("validate --json");
    let mut c: Vec<String> =
        v.as_array().unwrap().iter().filter(|f| f["file"].as_str().unwrap().ends_with(rel)).map(|f| f["code"].as_str().unwrap().to_string()).collect();
    c.sort();
    c
}

#[test]
fn the_findings_are_those_of_validate_config() {
    let (mut lsp, model) = start(json!({"configuration": CONF}), &[]);
    for rel in [BASE, "Requirements/REQ-FXPARENT-001.md", "Parts/Base.md", "Configurations/CONF-FX-001.md"] {
        let p = model.join(rel);
        lsp.did_open(&p, "markdown", &std::fs::read_to_string(&p).unwrap());
        let d = lsp.wait_for_diagnostics(&p, WAIT, |_| true).unwrap();
        let mut got = codes(&d);
        got.sort();
        assert_eq!(got, projected_codes(&model, rel), "{rel}: {d}");
    }
    lsp.shutdown();
}

#[test]
fn projected_diagnostics_cover_unsaved_buffers() {
    let (mut lsp, model) = start(json!({"configuration": CONF, "validateDebounceMs": 30}), &[SAT]);
    let sat = model.join(SAT);
    let disk = std::fs::read_to_string(&sat).unwrap();
    let before = dir_hash(&model);

    // Gated on in the buffer, not saved: the element is active, its projected findings are shown.
    lsp.did_change(&sat, 2, &disk.replace("appliesWhen: Features::Link::Sat", "appliesWhen: Features::Link::LoRa"));
    let on = lsp.wait_for_diagnostics(&sat, WAIT, |p| !is_hint(p)).expect("active once the buffer gates it on");
    assert!(on["diagnostics"].as_array().unwrap().iter().all(|d| d["tags"].is_null()), "{on}");
    lsp.did_change(&sat, 3, &disk);
    assert!(lsp.wait_for_diagnostics(&sat, WAIT, is_hint).is_some(), "the hint is back with the saved text");

    // A new, unsaved requirement derived from the gated-off one: the escaping reference (W019).
    let new = model.join("Requirements/REQ-FXNEW-001.md");
    let text = "---\ntype: Requirement\nid: REQ-FXNEW-001\nname: \"New\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FXSAT-001]\nbreakdownAdr: ADR-FX-001\n---\n\nThe system shall be new.\n";
    lsp.did_open(&new, "markdown", text);
    let d = lsp.wait_for_diagnostics(&new, WAIT, has("W019")).expect("W019 for the escaping derivedFrom");
    assert!(d["diagnostics"].as_array().unwrap().iter().any(|x| x["message"].as_str().unwrap().contains("REQ-FXSAT-001")), "{d}");
    // The document-local pass of an edit keeps the projection: no E106 of the whole model.
    lsp.did_change(&new, 2, &text.replace("id: REQ-FXNEW-001", "id: REQ-FXNEW-1"));
    let local = lsp.wait_for_diagnostics(&new, WAIT, has("E006")).expect("E006 for the unsaved bad id");
    assert!(!has("E106")(&local), "{local}");
    assert!(!new.exists());
    assert_eq!(dir_hash(&model), before, "the server never writes the model");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-028: hover and code lens --------------------------------------------------------

#[test]
fn hover_and_lens_say_whether_the_element_is_active_and_why() {
    let (mut lsp, model) = start(json!({"configuration": CONF}), &[SAT, BASE]);
    let sat = model.join(SAT);
    let h = hover_text(&lsp.hover(&sat, 2, 6));
    assert!(h.contains("**Not active in `CONF-FX-001`**: `appliesWhen: Features::Link::Sat`"), "{h}");
    assert!(h.contains("- `Features::Link::Sat`: not selected"), "{h}");
    // On the `appliesWhen:` key, after the Configurations it is active in.
    let k = hover_text(&lsp.hover(&sat, 7, 2));
    assert!(k.contains("Active in 0 of 1 configuration") && k.contains("**Not active in `CONF-FX-001`**"), "{k}");
    let base = model.join(BASE);
    let b = hover_text(&lsp.hover(&base, 2, 6));
    assert!(b.contains("**Active in `CONF-FX-001`**: no `appliesWhen`"), "{b}");

    let lens = lsp.code_lens(&sat);
    let titles: Vec<&str> = lens.as_array().unwrap().iter().filter_map(|l| l["command"]["title"].as_str()).collect();
    assert!(titles.contains(&"active in 0 of 1 configuration · not active in CONF-FX-001"), "{titles:?}");
    lsp.shutdown();
}

/// A verifier and a child of `REQ-FX-001` gated on the satellite link (off in CONF-FX-001), and an
/// ungated test case whose suspect links point at `REQ-FX-001` and at the gated-off satellite
/// requirement (GH #383 owner decision: the lens counts the projection).
fn add_gated_links(model: &Path) {
    let w = |rel: &str, text: &str| std::fs::write(model.join(rel), text).unwrap();
    let stale = "\"blake3:0000000000000000000000000000000000000000000000000000000000000000\"";
    w("Verification/TC-FXSAT-001.md", "---\ntype: TestCase\nid: TC-FXSAT-001\nname: \"Satellite test\"\nstatus: draft\ntestLevel: L2\nappliesWhen: Features::Link::Sat\nverifies:\n  - REQ-FX-001\n---\n\n```gherkin\nFeature: Sat\n  Scenario: sat\n    Given the satellite link\n```\n");
    w("Requirements/REQ-FXSATCHILD-001.md", "---\ntype: Requirement\nid: REQ-FXSATCHILD-001\nname: \"Satellite child\"\nstatus: draft\nreqDomain: software\nreqClass: system\nappliesWhen: Features::Link::Sat\nderivedFrom: [REQ-FX-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nWhen the satellite link is selected, the system shall derive this.\n");
    w("Verification/TC-FXLENS-001.md", &format!("---\ntype: TestCase\nid: TC-FXLENS-001\nname: \"Lens test\"\nstatus: draft\ntestLevel: L2\nverifies:\n  - REQ-FX-001\n  - REQ-FXSAT-001\ntraceBaselines:\n  REQ-FX-001: {stale}\n  REQ-FXSAT-001: {stale}\n---\n\n```gherkin\nFeature: Lens\n  Scenario: lens\n    Given the fixture\n```\n"));
}

fn lens_titles(lsp: &mut Lsp, path: &Path) -> Vec<String> {
    lsp.code_lens(path).as_array().unwrap().iter().filter_map(|l| l["command"]["title"].as_str().map(String::from)).collect()
}

#[test]
fn with_a_configuration_selected_the_trace_lens_counts_the_projection() {
    let model = fixture_copy();
    add_gated_links(&model);
    let base = model.join(BASE);
    let tc = model.join("Verification/TC-FXLENS-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    assert!(lens_titles(&mut lsp, &base).contains(&"3 verifiedBy · 1 derivedChildren".to_string()), "{:?}", lens_titles(&mut lsp, &base));
    assert!(lens_titles(&mut lsp, &tc).contains(&"2 suspect links".to_string()), "{:?}", lens_titles(&mut lsp, &tc));
    // CONF-FX-001 leaves the satellite verifier, child and requirement out.
    lsp.did_change_configuration(json!({"syscribe": {"configuration": CONF}}));
    assert!(lens_titles(&mut lsp, &base).contains(&"2 verifiedBy".to_string()), "{:?}", lens_titles(&mut lsp, &base));
    assert!(lens_titles(&mut lsp, &tc).contains(&"1 suspect link".to_string()), "{:?}", lens_titles(&mut lsp, &tc));
    lsp.shutdown();
}

// ---- Work-done progress while a configuration switch recomputes (GH #383 follow-up) ---------------

#[test]
fn a_configuration_switch_reports_standard_work_done_progress_to_a_client_that_supports_it() {
    let model = fixture_copy();
    let base = model.join(BASE);
    let mut lsp = Lsp::start(&model);
    lsp.initialize_with(json!({"window": {"workDoneProgress": true}}), json!({"validateDebounceMs": 30}));
    lsp.did_open(&base, "markdown", &std::fs::read_to_string(&base).unwrap());
    lsp.wait_for_diagnostics(&base, WAIT, |_| true).unwrap();
    lsp.did_change_configuration(json!({"syscribe": {"configuration": CONF}}));
    let begin = lsp.wait_for_notification("$/progress");
    let end = lsp.wait_for_notification("$/progress");
    let create = lsp.server_requests.iter().find(|r| r["method"] == "window/workDoneProgress/create").expect("a token is created first").clone();
    assert_eq!(begin["token"], create["params"]["token"]);
    assert_eq!(end["token"], create["params"]["token"]);
    assert_eq!(begin["value"]["kind"], "begin");
    assert_eq!(begin["value"]["message"], "switching to CONF-FX-001");
    assert_eq!(end["value"]["kind"], "end");
    lsp.shutdown();

    // A client that does not declare it gets no progress and no request.
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_change_configuration(json!({"syscribe": {"configuration": CONF}}));
    lsp.code_lens(&base);
    assert!(lsp.server_requests.is_empty() && !lsp.notifications.iter().any(|n| n["method"] == "$/progress"), "{:?}", lsp.notifications);
    lsp.shutdown();
}

// ---- TC-TRS-LSP-029: syscribe.validateAllConfigurations -----------------------------------------

#[test]
fn validate_all_configurations_returns_the_summary_of_validate_all_configs() {
    let (mut lsp, model) = start(json!({}), &[]);
    let init_commands = {
        let mut l = Lsp::start(&model);
        let r = l.initialize();
        l.shutdown();
        r["capabilities"]["executeCommandProvider"]["commands"].clone()
    };
    assert!(init_commands.as_array().unwrap().iter().any(|c| c == "syscribe.validateAllConfigurations"), "{init_commands}");
    let before = dir_hash(&model);
    let r = lsp.execute_command("syscribe.validateAllConfigurations", json!([]));
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&model).args(["validate", "--all-configs", "--json"]).output().unwrap();
    let cli: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["configurations"], cli, "the rows of `validate --all-configs --json`");
    assert_eq!(r["result"], "pass");
    assert_eq!(r["summary"], "1 configuration(s): 1 pass, 0 gate, 0 error");

    // An unsaved edit counts, as for diagnostics: a malformed id is an error in every variant.
    let base = model.join(BASE);
    let disk = std::fs::read_to_string(&base).unwrap();
    lsp.did_open(&base, "markdown", &disk);
    lsp.wait_for_diagnostics(&base, WAIT, |_| true).unwrap();
    lsp.did_change(&base, 2, &disk.replace("id: REQ-FX-001", "id: REQ-FX-1"));
    let r = lsp.execute_command("syscribe.validateAllConfigurations", json!([]));
    assert_eq!(r["result"], "error", "{r}");
    assert_eq!(r["summary"], "1 configuration(s): 0 pass, 0 gate, 1 error — FAIL", "{r}");
    assert_eq!(dir_hash(&model), before, "read-only");
    lsp.shutdown();
}

// ---- No configuration selected: the output of today ---------------------------------------------

/// Every document's diagnostics, the hover of its first lines and its code lenses.
fn everything(lsp: &mut Lsp, model: &Path, files: &[PathBuf]) -> Vec<(String, Value, Vec<Value>, Value)> {
    let mut out = Vec::new();
    for f in files {
        lsp.did_open(f, "markdown", &std::fs::read_to_string(f).unwrap());
        let d = lsp.wait_for_diagnostics(f, WAIT, |_| true).unwrap();
        let hovers = (1..9).map(|l| lsp.hover(f, l, 3)).collect();
        let lens = lsp.code_lens(f);
        lsp.did_close(f);
        lsp.wait_for_diagnostics(f, WAIT, |p| p["diagnostics"].as_array().is_some_and(|a| a.is_empty())).unwrap();
        out.push((f.strip_prefix(model).unwrap().display().to_string(), d, hovers, lens));
    }
    out
}

fn model_files(model: &Path) -> Vec<PathBuf> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "md") {
                out.push(p);
            }
        }
    }
    let mut v = Vec::new();
    walk(model, &mut v);
    v
}

#[test]
fn with_no_configuration_selected_the_output_is_unchanged() {
    let model = fixture_copy();
    // Verifiers, children and suspect targets outside CONF-FX-001: with no configuration they all count.
    add_gated_links(&model);
    let files = model_files(&model);
    let run = |options: Option<Value>, toggle: bool| {
        let mut lsp = Lsp::start(&model);
        match options {
            Some(o) => lsp.initialize_with_options(o),
            None => lsp.initialize(),
        };
        if toggle {
            // Selected, then cleared again: back to the whole model.
            lsp.did_change_configuration(json!({"syscribe": {"configuration": CONF}}));
            lsp.did_change_configuration(json!({"syscribe": {"configuration": null}}));
        }
        let all = everything(&mut lsp, &model, &files);
        lsp.shutdown();
        all
    };
    let plain = run(None, false);
    assert_eq!(plain, run(Some(json!({"syscribe": {"configuration": ""}})), false), "an empty setting is no setting");
    assert_eq!(plain, run(None, true), "a setting cleared live is no setting");

    // And the diagnostics are the whole model's findings, as `validate` reports them. Since GH #386 every
    // one also links its code to the rule reference (`codeDescription`), configuration or not: that is the
    // only addition, and it is the same in all three runs above.
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&model).args(["validate", "--json"]).output().unwrap();
    let findings: Value = serde_json::from_slice(&out.stdout).unwrap();
    let root = model.canonicalize().unwrap();
    for (rel, d, hovers, lens) in &plain {
        let mut got: Vec<(String, String)> = d["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| {
                assert!(x.get("tags").is_none() && x.get("data").is_none(), "{rel}: {x}");
                let href = x["codeDescription"]["href"].as_str().unwrap_or_else(|| panic!("{rel}: no codeDescription: {x}"));
                assert!(href.starts_with("https://sjames.github.io/syscribe/validation/rules/#"), "{rel}: {x}");
                (x["code"].as_str().unwrap().to_string(), x["message"].as_str().unwrap().to_string())
            })
            .collect();
        let mut want: Vec<(String, String)> = findings
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| {
                let p = Path::new(f["file"].as_str().unwrap());
                let p = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap().join(p) };
                p.canonicalize().map(|p| p == root.join(rel)).unwrap_or(false)
            })
            .map(|f| (f["code"].as_str().unwrap().to_string(), f["message"].as_str().unwrap().to_string()))
            .collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "{rel}");
        for h in hovers {
            assert!(!hover_text(h).contains("in `CONF-FX-001`**"), "{rel}: {h}");
        }
        assert!(!lens.to_string().contains("in CONF-FX-001"), "{rel}: {lens}");
    }
    let lens_of = |rel: &str| plain.iter().find(|(r, ..)| r == rel).map(|(_, _, _, l)| l.to_string()).unwrap();
    assert!(lens_of(BASE).contains("3 verifiedBy · 1 derivedChildren"), "{}", lens_of(BASE));
    assert!(lens_of("Verification/TC-FXLENS-001.md").contains("2 suspect links"), "{}", lens_of("Verification/TC-FXLENS-001.md"));
}

// ---- Latency of a configuration switch ----------------------------------------------------------

/// `n` elements: a feature model of two alternatives, a Configuration per alternative, and
/// requirements, test cases and parts of which every other one is gated on one alternative.
fn synthetic_model(n: usize) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe-lsp-cfg-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Features/Link")).unwrap();
    std::fs::create_dir_all(root.join("Configurations")).unwrap();
    std::fs::write(root.join("Features/_index.md"), "---\ntype: Package\nname: Features\n---\n").unwrap();
    std::fs::write(root.join("Features/Link.md"), "---\ntype: FeatureDef\nid: FEAT-SYNLINK\nname: Link\nmandatory: true\ngroupKind: alternative\n---\n").unwrap();
    for f in ["LoRa", "Sat"] {
        std::fs::write(root.join(format!("Features/Link/{f}.md")), format!("---\ntype: FeatureDef\nid: FEAT-SYN{}\nname: {f}\n---\n", f.to_uppercase())).unwrap();
    }
    for (i, (on, off)) in [("LoRa", "Sat"), ("Sat", "LoRa")].iter().enumerate() {
        std::fs::write(
            root.join(format!("Configurations/CONF-SYN-00{}.md", i + 1)),
            format!("---\ntype: Configuration\nid: CONF-SYN-00{}\nname: \"{on}\"\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Link: true\n  Features::Link::{on}: true\n  Features::Link::{off}: false\n---\n", i + 1),
        )
        .unwrap();
    }
    for i in 0..n {
        let pkg = root.join(format!("Pkg{:03}", i % 100));
        std::fs::create_dir_all(&pkg).unwrap();
        let gate = match i % 4 {
            0 => "appliesWhen: Features::Link::LoRa\n",
            2 => "appliesWhen: Features::Link::Sat\n",
            _ => "",
        };
        let (file, text) = match i % 3 {
            0 => (format!("REQ-SYN-{i:05}.md"), format!("---\ntype: Requirement\nid: REQ-SYN-{i:05}\nname: \"Requirement {i}\"\nstatus: draft\nreqDomain: software\n{gate}---\n\nThe system shall {i}.\n")),
            1 => (
                format!("TC-SYN-{i:05}.md"),
                format!("---\ntype: TestCase\nid: TC-SYN-{i:05}\nname: \"Test {i}\"\nstatus: draft\ntestLevel: L1\nverifies: [REQ-SYN-{:05}]\n{gate}---\n", i - 1),
            ),
            _ => (format!("Part{i:05}.md"), format!("---\ntype: PartDef\nname: Part{i:05}\n{gate}---\n\nPart {i}.\n")),
        };
        std::fs::write(pkg.join(file), text).unwrap();
    }
    root
}

#[test]
#[ignore = "builds a 10,000-element model; run with --ignored (measured in the notes of GH #383)"]
fn a_configuration_switch_republishes_on_a_10k_element_model() {
    let model = synthetic_model(10_000);
    let gated = model.join("Pkg000/REQ-SYN-00000.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize_with_options(json!({"validateDebounceMs": 0}));
    lsp.did_open(&gated, "markdown", &std::fs::read_to_string(&gated).unwrap());
    lsp.wait_for_diagnostics(&gated, Duration::from_secs(120), |_| true).unwrap();
    let mut times = Vec::new();
    for (k, conf) in ["CONF-SYN-002", "CONF-SYN-001", "CONF-SYN-002", "", "CONF-SYN-002", "CONF-SYN-001", "CONF-SYN-002"].iter().enumerate() {
        let t = std::time::Instant::now();
        lsp.did_change_configuration(json!({"syscribe": {"configuration": conf}}));
        let want_hint = *conf == "CONF-SYN-002";
        let p = lsp
            .wait_for_diagnostics(&gated, Duration::from_secs(120), |p| p["diagnostics"].as_array().unwrap().iter().any(|d| d["tags"].is_array()) == want_hint)
            .unwrap_or_else(|| panic!("switch {k} to {conf:?}"));
        times.push(t.elapsed());
        let _ = p;
    }
    times.sort();
    eprintln!("configuration switch on 10,000 elements: median {:?}, min {:?}, max {:?}", times[times.len() / 2], times[0], times[times.len() - 1]);
    lsp.shutdown();
    let _ = std::fs::remove_dir_all(&model);
}
