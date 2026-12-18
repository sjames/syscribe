//! Integration tests for `syscribe lsp` frontmatter key completion, element skeletons, key hover
//! and value hints (GH #381).
//! Realises TC-TRS-LSP-017 (key completion), TC-TRS-LSP-018 (skeletons), TC-TRS-LSP-019 (key
//! hover) and TC-TRS-LSP-020 (value hints). TC-TRS-LSP-021 (the catalogue follows the field
//! reference) is the unit test in `crates/syscribe/src/lsp/fields.rs`.

mod common;
use common::*;

use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn items(res: &Value) -> Vec<Value> {
    res.as_array().cloned().or_else(|| res.get("items").and_then(|i| i.as_array()).cloned()).unwrap_or_default()
}

fn labels(res: &Value) -> Vec<String> {
    items(res).into_iter().filter_map(|i| i.get("label").and_then(|l| l.as_str()).map(String::from)).collect()
}

fn item<'a>(all: &'a [Value], label: &str) -> &'a Value {
    all.iter().find(|i| i["label"] == label).unwrap_or_else(|| panic!("no item {label}: {:?}", all.iter().map(|i| &i["label"]).collect::<Vec<_>>()))
}

fn hover_text(res: &Value) -> String {
    let c = &res["contents"];
    c.get("value").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| c.to_string())
}

/// UTF-16 position → byte offset (the test texts are ASCII).
fn offset(text: &str, line: u64, ch: u64) -> usize {
    let mut off = 0;
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if i as u64 == line {
            return off + (ch as usize).min(l.trim_end_matches('\n').len());
        }
        off += l.len();
    }
    text.len()
}

/// Apply a completion item's `textEdit` and `additionalTextEdits` to `text`.
fn apply(text: &str, item: &Value) -> String {
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut push = |e: &Value| {
        let r = &e["range"];
        let s = offset(text, r["start"]["line"].as_u64().unwrap(), r["start"]["character"].as_u64().unwrap());
        let en = offset(text, r["end"]["line"].as_u64().unwrap(), r["end"]["character"].as_u64().unwrap());
        edits.push((s, en, e["newText"].as_str().unwrap().to_string()));
    };
    push(&item["textEdit"]);
    for e in item["additionalTextEdits"].as_array().cloned().unwrap_or_default() {
        push(&e);
    }
    edits.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = text.to_string();
    for (s, e, t) in edits {
        out.replace_range(s..e, &t);
    }
    out
}

/// The text a snippet inserts when each tab stop keeps its placeholder, or takes `fill[n]`.
fn unsnippet(s: &str, fill: &[(u32, &str)]) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            }
            '$' if chars.peek() == Some(&'{') => {
                chars.next();
                let num: String = std::iter::from_fn(|| chars.next_if(|c| c.is_ascii_digit())).collect();
                // `${n:placeholder}`, or an empty `${n}`.
                let placeholder: String = match chars.next() {
                    Some(':') => {
                        let p: String = std::iter::from_fn(|| chars.next_if(|c| *c != '}')).collect();
                        chars.next();
                        p
                    }
                    Some('}') => String::new(),
                    other => panic!("a tab stop, got {other:?}"),
                };
                let n: u32 = num.parse().unwrap();
                out.push_str(fill.iter().find(|(k, _)| *k == n).map(|(_, v)| *v).unwrap_or(&placeholder));
            }
            _ => out.push(c),
        }
    }
    out
}

/// Errors `validate` reports for `file`.
fn errors_for(model: &Path, file: &Path) -> Vec<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(["validate", "--json"]).output().expect("run validate");
    let v: Value = serde_json::from_slice(&out.stdout).expect("validate --json");
    let name = file.file_name().unwrap().to_string_lossy().to_string();
    v.as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f["severity"] == "error" && f["file"].as_str().is_some_and(|p| p.ends_with(&name)))
        .map(|f| format!("{} {}", f["code"], f["message"]))
        .collect()
}

fn model_ids(model: &Path) -> Vec<String> {
    let mut ids = Vec::new();
    fn walk(d: &Path, ids: &mut Vec<String>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, ids);
            } else if p.extension().is_some_and(|x| x == "md") {
                let t = std::fs::read_to_string(&p).unwrap_or_default();
                ids.extend(t.lines().filter_map(|l| l.strip_prefix("id: ")).map(|s| s.trim().to_string()));
            }
        }
    }
    walk(model, &mut ids);
    ids
}

const REQ_BUFFER: &str = "---\ntype: Requirement\nid: REQ-FX-001\nname: \"Fixture requirement for MCP tests\"\n\nreqClass: system\n---\n\nBody.\n";

// ---- TC-TRS-LSP-017: key completion ------------------------------------------------------

#[test]
fn key_completion_in_a_requirement_offers_requirement_fields_not_partdef_fields() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FX-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_open(&path, "markdown", REQ_BUFFER);
    // Line 4 is the empty line in the frontmatter (unsaved: read from the buffer).
    let res = lsp.completion(&path, 4, 0);
    let labels = labels(&res);
    for want in ["reqDomain", "verificationMethod", "derivedFrom", "breakdownAdr", "status"] {
        assert!(labels.contains(&want.to_string()), "{want} offered: {labels:?}");
    }
    for not in ["supertype", "isDeploymentPackage", "ram", "connections", "testLevel"] {
        assert!(!labels.contains(&not.to_string()), "{not} must not be offered to a Requirement: {labels:?}");
    }
    // Already set in the frontmatter.
    for set in ["type", "id", "name", "reqClass"] {
        assert!(!labels.contains(&set.to_string()), "{set} is already set: {labels:?}");
    }
    // Required first: `status` is the only required field still missing.
    let all = items(&res);
    let mut sorted = all.clone();
    sorted.sort_by(|a, b| a["sortText"].as_str().unwrap_or("").cmp(b["sortText"].as_str().unwrap_or("")));
    assert_eq!(sorted[0]["label"], "status", "required field first: {:?}", sorted.iter().take(3).map(|i| &i["label"]).collect::<Vec<_>>());
    assert!(item(&all, "status")["detail"].as_str().unwrap().contains("required"));

    // detail, documentation and a snippet.
    let rd = item(&all, "reqDomain");
    assert_eq!(rd["insertTextFormat"], 2, "snippet");
    let snippet = rd["insertText"].as_str().unwrap();
    assert!(snippet.starts_with("reqDomain: ${1|"), "{snippet}");
    for v in ["system", "hardware", "software"] {
        assert!(snippet.contains(v), "{snippet}");
    }
    let df = item(&all, "derivedFrom");
    assert!(df["insertText"].as_str().unwrap().contains("\n  - "), "list scaffold: {}", df["insertText"]);
    let ba = item(&all, "breakdownAdr");
    let doc = ba["documentation"]["value"].as_str().unwrap_or("");
    assert!(doc.contains("decomposition rationale"), "documentation: {doc}");
    lsp.shutdown();
}

#[test]
fn key_completion_in_a_partdef_offers_partdef_fields() {
    let model = fixture_copy();
    let path = model.join("Parts/Base.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_open(&path, "markdown", "---\ntype: PartDef\nname: Base\n\n---\n\nBase.\n");
    let res = lsp.completion(&path, 3, 0);
    let labels = labels(&res);
    for want in ["supertype", "isDeploymentPackage", "features", "satisfies", "domain"] {
        assert!(labels.contains(&want.to_string()), "{want} offered: {labels:?}");
    }
    for not in ["reqDomain", "breakdownAdr", "verificationMethod", "testLevel"] {
        assert!(!labels.contains(&not.to_string()), "{not} must not be offered to a PartDef: {labels:?}");
    }
    lsp.shutdown();
}

#[test]
fn key_completion_in_a_partial_key_still_offers_keys() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FX-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_open(&path, "markdown", &REQ_BUFFER.replace("\n\nreqClass", "\nbreak\nreqClass"));
    let res = lsp.completion(&path, 4, 5);
    assert!(labels(&res).contains(&"breakdownAdr".to_string()), "{:?}", labels(&res));
    lsp.shutdown();
}

#[test]
fn an_entry_of_quantities_offers_kind_value_and_unit() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FX-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let text = REQ_BUFFER.replace("\n\nreqClass", "\nquantities:\n  - \nreqClass");
    lsp.did_open(&path, "markdown", &text);
    // Line 5 is `  - `.
    let res = lsp.completion(&path, 5, 4);
    let mut labels = labels(&res);
    labels.sort();
    assert_eq!(labels, vec!["kind", "unit", "value"]);
    // The entry key `kind` has its values as a choice.
    let k = item(&items(&res), "kind").clone();
    assert!(k["insertText"].as_str().unwrap().contains("ftti"), "{}", k["insertText"]);
    lsp.shutdown();
}

#[test]
fn an_entry_of_transitions_offers_the_transition_keys() {
    let model = fixture_copy();
    let path = model.join("Parts/Machine.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_open(&path, "markdown", "---\ntype: StateDef\nname: Machine\ntransitions:\n  - source: Idle\n    \n---\n");
    let res = lsp.completion(&path, 5, 4);
    let labels = labels(&res);
    for want in ["target", "accept", "guard", "effect"] {
        assert!(labels.contains(&want.to_string()), "{want} offered: {labels:?}");
    }
    lsp.shutdown();
}

#[test]
fn a_cross_reference_list_value_still_completes_ids() {
    // The existing value completion of TC-TRS-LSP-008 is not displaced by key completion.
    let model = fixture_copy();
    let tc_path = model.join("Verification/TC-FX-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let res = lsp.completion(&tc_path, 7, 8);
    let labels = labels(&res);
    assert!(!labels.is_empty() && labels.iter().all(|l| l.starts_with("REQ-")), "{labels:?}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-018: skeletons ------------------------------------------------------------

/// The labels offered, and the document after the skeleton `label` is applied (its tab stops
/// filled from `fill`, else left at their placeholders).
fn skeleton_for(lsp: &mut Lsp, path: &Path, text: &str, line: u32, label: &str, fill: &[(u32, &str)]) -> (Vec<String>, String) {
    lsp.did_open(path, "markdown", text);
    let res = lsp.completion(path, line, 0);
    let all = items(&res);
    let labels: Vec<String> = all.iter().filter_map(|i| i["label"].as_str().map(String::from)).collect();
    let mut it = item(&all, label).clone();
    assert_eq!(it["insertTextFormat"], 2, "a snippet");
    let snippet = it["textEdit"]["newText"].as_str().unwrap().to_string();
    it["textEdit"]["newText"] = Value::String(unsnippet(&snippet, fill));
    (labels, apply(text, &it))
}

#[test]
fn an_empty_file_offers_a_requirement_skeleton_with_an_unused_id_that_validates() {
    let model = fixture_copy();
    let path = model.join("Requirements/NewRequirement.md");
    let before = model_ids(&model);
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let (labels, text) = skeleton_for(&mut lsp, &path, "", 0, "Requirement (skeleton)", &[]);
    for t in ["TestCase (skeleton)", "ADR (skeleton)", "PartDef (skeleton)"] {
        assert!(labels.contains(&t.to_string()), "{t}: {labels:?}");
    }
    lsp.shutdown();
    assert!(text.starts_with("---\ntype: Requirement\n"), "{text}");
    let id = text.lines().find_map(|l| l.strip_prefix("id: ")).expect("an id line").trim().to_string();
    assert!(!before.contains(&id), "{id} is already used");
    assert!(!id.contains("PREFIX"), "{id}");
    // The directory's own prefix (REQ-FX: REQ-FX-001, REQ-FX-003), next free number.
    assert_eq!(id, "REQ-FX-004");
    std::fs::write(&path, &text).unwrap();
    let errs = errors_for(&model, &path);
    assert!(errs.is_empty(), "the skeleton validates with no error: {errs:?}\n{text}");
}

#[test]
fn a_type_only_file_offers_only_its_skeleton_and_it_validates() {
    let model = fixture_copy();
    let path = model.join("Verification/NewTest.md");
    let before = model_ids(&model);
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    // A test case must verify something (E013): the skeleton's `verifies:` target is its first tab stop.
    let (labels, text) = skeleton_for(&mut lsp, &path, "---\ntype: TestCase\n---\n\n", 3, "TestCase (skeleton)", &[(1, "REQ-FX-001")]);
    lsp.shutdown();
    let skeletons: Vec<&String> = labels.iter().filter(|l| l.ends_with("(skeleton)")).collect();
    assert_eq!(skeletons, vec!["TestCase (skeleton)"]);
    assert!(text.starts_with("---\ntype: TestCase\n"), "{text}");
    assert_eq!(text.matches("type: TestCase").count(), 1, "the type line is replaced, not duplicated:\n{text}");
    let id = text.lines().find_map(|l| l.strip_prefix("id: ")).unwrap().trim().to_string();
    assert!(!before.contains(&id) && !id.contains("PREFIX"), "{id}");
    assert!(text.contains("verifies:\n  - REQ-FX-001\n"), "the filled tab stop:\n{text}");
    std::fs::write(&path, &text).unwrap();
    let errs = errors_for(&model, &path);
    assert!(errs.is_empty(), "{errs:?}\n{text}");
}

#[test]
fn the_adr_and_partdef_skeletons_validate() {
    let model = fixture_copy();
    for (file, label) in [("Decisions/NewDecision.md", "ADR (skeleton)"), ("Parts/NewPart.md", "PartDef (skeleton)")] {
        let path = model.join(file);
        let mut lsp = Lsp::start(&model);
        lsp.initialize();
        let (_, text) = skeleton_for(&mut lsp, &path, "", 0, label, &[]);
        lsp.shutdown();
        if label.starts_with("PartDef") {
            assert!(text.contains("\nname: NewPart\n"), "name-identified: the name is the file stem\n{text}");
        }
        std::fs::write(&path, &text).unwrap();
        let errs = errors_for(&model, &path);
        assert!(errs.is_empty(), "{label}: {errs:?}\n{text}");
    }
}

/// The findings `validate` reports for `file` that say a reference does not resolve.
fn unresolved_for(model: &Path, file: &Path) -> Vec<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(["validate", "--json"]).output().expect("run validate");
    let v: Value = serde_json::from_slice(&out.stdout).expect("validate --json");
    let name = file.file_name().unwrap().to_string_lossy().to_string();
    v.as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f["file"].as_str().is_some_and(|p| p.ends_with(&name)))
        .map(|f| format!("{} {}", f["code"].as_str().unwrap_or(""), f["message"].as_str().unwrap_or("")))
        .filter(|m| {
            let m = m.to_lowercase();
            m.contains("resolve") || m.contains("not found") || m.contains("unknown element") || m.contains("does not exist")
        })
        .collect()
}

/// Every tab stop of `snippet` emptied: its placeholder text removed.
fn stops_removed(snippet: &str) -> String {
    let n = snippet.matches("${").count() as u32;
    let fill: Vec<(u32, &str)> = (1..=n + 1).map(|k| (k, "")).collect();
    unsnippet(snippet, &fill)
}

#[test]
fn skeletons_leave_no_example_reference_that_fails_to_resolve() {
    // The example cross-references some templates carry (`typedBy: SomePackage::SomePartDef`,
    // `featureModel: Features::MyFeatureDef`, ...) are empty tab stops in the skeleton, and so are
    // the `-PREFIX-` placeholder ids in reference fields (`fromZone: ZN-PREFIX-001`,
    // `relatedSafetyGoal: SG-PREFIX-001`, `faultSet: [FTE-PREFIX-001, ...]`, GH #383): a skeleton
    // left unfilled, whether its stops are emptied or accepted with their placeholder text, names
    // nothing that does not exist.
    let model = fixture_copy();
    let mut failures = Vec::new();
    // GH #383 owner decision: also the templates that fill testCases:, reviews:, hazardousEvents:,
    // topEvent:, damageScenarios:, hazardRef:, assets: and threatScenarios: with a `-PREFIX-` id.
    for ty in [
        "Part", "Allocation", "Configuration", "Zone", "Conduit", "Asset", "ResidualRisk", "TestPlan", "ReviewRecord", "SafetyGoal", "FaultTree",
        "DamageScenario", "ThreatScenario", "CybersecurityGoal",
    ] {
        let path = model.join(format!("Parts/New{ty}.md"));
        let mut lsp = Lsp::start(&model);
        lsp.initialize();
        lsp.did_open(&path, "markdown", "");
        let all = items(&lsp.completion(&path, 0, 0));
        lsp.shutdown();
        let snippet = item(&all, &format!("{ty} (skeleton)"))["textEdit"]["newText"].as_str().unwrap().to_string();
        for (how, text) in [("stops emptied", stops_removed(&snippet)), ("placeholders accepted", unsnippet(&snippet, &[]))] {
            std::fs::write(&path, &text).unwrap();
            let unresolved = unresolved_for(&model, &path);
            if !unresolved.is_empty() {
                failures.push(format!("{ty} ({how}): {unresolved:?}\n{text}"));
            }
            let fm: String = text.lines().skip(1).take_while(|l| *l != "---").filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
            let leftover: Vec<&str> = fm.lines().filter(|l| l.contains("PREFIX") && !l.starts_with("id:")).collect();
            if !leftover.is_empty() {
                failures.push(format!("{ty} ({how}): a -PREFIX- placeholder reference is left: {leftover:?}"));
            }
            std::fs::remove_file(&path).unwrap();
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn skeleton_example_references_are_empty_tab_stops_and_the_template_is_unchanged() {
    let model = fixture_copy();
    let path = model.join("Parts/NewThing.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_open(&path, "markdown", "");
    let all = items(&lsp.completion(&path, 0, 0));
    lsp.shutdown();
    let part = item(&all, "Part (skeleton)")["textEdit"]["newText"].as_str().unwrap().to_string();
    assert!(part.contains("\ntypedBy: ${1}\n"), "{part}");
    assert!(part.contains("#   - REQ-PREFIX-001"), "a commented example line is kept as it is:\n{part}");
    let cfg = item(&all, "Configuration (skeleton)")["textEdit"]["newText"].as_str().unwrap().to_string();
    assert!(cfg.contains("\nfeatureModel: ${") && !cfg.contains("MyFeatureDef") && !cfg.contains("FeatureA"), "{cfg}");
    let zone = item(&all, "Zone (skeleton)")["textEdit"]["newText"].as_str().unwrap().to_string();
    assert!(!zone.contains("PLCController"), "{zone}");
    // GH #383: a `-PREFIX-` id in a reference field is an empty stop; a TestCase's `verifies:` keeps its placeholder.
    let conduit = item(&all, "Conduit (skeleton)")["textEdit"]["newText"].as_str().unwrap().to_string();
    assert!(conduit.contains("\nfromZone: ${") && !conduit.contains("ZN-PREFIX"), "{conduit}");
    let tc = item(&all, "TestCase (skeleton)")["textEdit"]["newText"].as_str().unwrap().to_string();
    assert!(tc.contains(":REQ-PREFIX-001}"), "the verifies: target stays a tab stop with its placeholder:\n{tc}");
    // GH #383 owner decision: these reference fields are empty stops too; PlanningItem achieves: stays one.
    for (ty, key, gone) in [
        ("TestPlan", "testCases:", "TC-PREFIX"),
        ("ReviewRecord", "reviews:", "  - REQ-PREFIX"),
        ("SafetyGoal", "hazardousEvents:", "HE-PREFIX"),
        ("FaultTree", "topEvent:", "SG-PREFIX"),
        ("ThreatScenario", "damageScenarios:", "DS-PREFIX"),
        ("DamageScenario", "hazardRef:", "HE-PREFIX"),
        ("DamageScenario", "assets:", "ASSET-PREFIX"),
        ("CybersecurityGoal", "threatScenarios:", "TS-PREFIX"),
        ("PlanningItem", "achieves:", "REQ-PREFIX"),
    ] {
        let sk = item(&all, &format!("{ty} (skeleton)"))["textEdit"]["newText"].as_str().unwrap().to_string();
        let fm: String = sk.lines().skip(1).take_while(|l| *l != "---").filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
        assert!(fm.contains(key) && !fm.contains(gone), "{ty}: {key} is an empty stop:\n{sk}");
    }
    // `syscribe template` itself is unchanged.
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["template", "Part"]).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("typedBy: SomePackage::SomePartDef"));
}

#[test]
fn a_file_named_as_an_unused_id_keeps_that_id() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FXNEW-042.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let (_, text) = skeleton_for(&mut lsp, &path, "", 0, "Requirement (skeleton)", &[]);
    lsp.shutdown();
    assert!(text.contains("\nid: REQ-FXNEW-042\n"), "{text}");
}

// ---- TC-TRS-LSP-019: key hover ------------------------------------------------------------

#[test]
fn hover_on_breakdown_adr_gives_its_description_and_e310() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FXCHILD-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    // Line 8 is `breakdownAdr: Decisions::ADR-FX-001`.
    let res = lsp.hover(&path, 8, 3);
    let md = hover_text(&res);
    assert!(md.contains("breakdownAdr"), "{md}");
    assert!(md.contains("decomposition rationale"), "{md}");
    assert!(md.contains("E310"), "{md}");
    lsp.shutdown();
}

#[test]
fn hover_on_status_says_required_and_lists_the_statuses() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FX-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let res = lsp.hover(&path, 4, 2);
    let md = hover_text(&res);
    assert!(md.to_lowercase().contains("required"), "{md}");
    for s in ["draft", "review", "approved", "implemented", "verified"] {
        assert!(md.contains(s), "{s}: {md}");
    }
    lsp.shutdown();
}

#[test]
fn hover_on_a_nested_entry_key_documents_its_values() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FX-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_open(&path, "markdown", &REQ_BUFFER.replace("\n\nreqClass", "\nquantities:\n  - kind: ftti\nreqClass"));
    let res = lsp.hover(&path, 5, 5);
    let md = hover_text(&res);
    for v in ["ftti", "latency", "wcet", "reaction"] {
        assert!(md.contains(v), "{v}: {md}");
    }
    lsp.shutdown();
}

#[test]
fn hover_on_an_element_reference_is_unchanged() {
    // REQ-TRS-LSP-005: the value of `breakdownAdr` still hovers as the ADR element.
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FXCHILD-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let md = hover_text(&lsp.hover(&path, 8, 30));
    assert!(md.contains("ADR-FX-001"), "{md}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-020: value hints ----------------------------------------------------------

#[test]
fn enumerated_values_carry_a_one_line_meaning() {
    let model = fixture_copy();
    let req = model.join("Requirements/REQ-FX-001.md");
    let tc = model.join("Verification/TC-FX-001.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let cases = [
        (&req, "Requirement", "status", "approved"),
        (&tc, "TestCase", "testLevel", "L5"),
        (&req, "Requirement", "reqDomain", "hardware"),
        (&req, "Requirement", "verificationMethod", "analysis"),
        (&req, "Requirement", "silLevel", "3"),
        (&req, "Requirement", "asilLevel", "D"),
    ];
    let mut version = 1;
    for (path, ty, field, value) in cases {
        let text = format!("---\ntype: {ty}\nid: X-001\nname: \"x\"\n{field}: \n---\n");
        version += 1;
        lsp.did_open(path, "markdown", &text);
        lsp.did_change(path, version, &text);
        let res = lsp.completion(path, 4, field.len() as u32 + 2);
        let all = items(&res);
        let labels: Vec<&str> = all.iter().filter_map(|i| i["label"].as_str()).collect();
        assert!(labels.contains(&value), "{field}: {value} in {labels:?}");
        for i in &all {
            let d = i["detail"].as_str().unwrap_or("");
            assert!(!d.trim().is_empty() && !d.contains('\n'), "{field}={}: one-line meaning, got {d:?}", i["label"]);
        }
    }
    lsp.shutdown();
}

// ---- Latency (REQ-TRS-LSP-017: under 50 ms on 10,000 elements) ---------------------------------

/// A synthetic model of `n` elements: requirements, test cases and part definitions in 100 packages.
fn synthetic_model(n: usize) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe-lsp-10k-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for i in 0..n {
        let pkg = root.join(format!("Pkg{:03}", i % 100));
        std::fs::create_dir_all(&pkg).unwrap();
        let (file, text) = match i % 3 {
            0 => (
                format!("REQ-SYN-{i:05}.md"),
                format!("---\ntype: Requirement\nid: REQ-SYN-{i:05}\nname: \"Requirement {i}\"\nstatus: draft\n\nreqDomain: software\n---\n\nThe system shall {i}.\n"),
            ),
            1 => (
                format!("TC-SYN-{i:05}.md"),
                format!("---\ntype: TestCase\nid: TC-SYN-{i:05}\nname: \"Test {i}\"\nstatus: draft\ntestLevel: L1\nverifies: [REQ-SYN-{:05}]\n---\n", i - 1),
            ),
            _ => (format!("Part{i:05}.md"), format!("---\ntype: PartDef\nname: Part{i:05}\n---\n\nPart {i}.\n")),
        };
        std::fs::write(pkg.join(file), text).unwrap();
    }
    root
}

fn median_ms(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

#[test]
#[ignore = "builds a 10,000-element model; run with --ignored (measured in the release notes of GH #381)"]
fn key_completion_hover_and_skeleton_answer_in_under_50_ms_on_10k_elements() {
    let model = synthetic_model(10_000);
    let req = model.join("Pkg000/REQ-SYN-00000.md");
    let empty = model.join("Pkg000/New.md");
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    // Warm-up: the first request waits for nothing but is excluded anyway.
    let _ = lsp.completion(&req, 5, 0);
    let time = |lsp: &mut Lsp, f: &dyn Fn(&mut Lsp) -> Value| {
        (0..7)
            .map(|_| {
                let t = std::time::Instant::now();
                let r = f(lsp);
                assert!(!r.is_null());
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect::<Vec<_>>()
    };
    let key = median_ms(time(&mut lsp, &|l| l.completion(&req, 5, 0)));
    let hover = median_ms(time(&mut lsp, &|l| l.hover(&req, 4, 2)));
    let value = median_ms(time(&mut lsp, &|l| l.completion(&req, 4, 9)));
    lsp.did_open(&empty, "markdown", "");
    let skeleton = median_ms(time(&mut lsp, &|l| l.completion(&empty, 0, 0)));
    lsp.shutdown();
    let _ = std::fs::remove_dir_all(&model);
    eprintln!("10k elements, median of 7: key completion {key:.1} ms, key hover {hover:.1} ms, value completion {value:.1} ms, skeleton {skeleton:.1} ms");
    for (what, ms) in [("key completion", key), ("key hover", hover), ("value completion", value), ("skeleton", skeleton)] {
        assert!(ms < 50.0, "{what}: {ms:.1} ms on 10,000 elements");
    }
}
