//! Link provenance of elements without a file of their own (GH #575, REQ-TRS-EVCODE-002/-004; TC-TRS-EVCODE-007).
//!
//! An annotated-source package's elements and a SysML v2 submodel's have no `.md` of their own: their
//! `linkProvenance:` lives on the anchor `_index.md` under `elementLinkProvenance:`, keyed by the element's
//! qualified name. `link-review accept` writes there, the coverage gate (`require_reviewed_links`) and
//! `link-review list` read there, and an agent's write that adds a review there is refused — through the CLI's
//! write guard and through MCP's `guarded_write`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

const CONFIG: &str = "[traceability]\nrequire_reviewed_links = true\n\n[agents]\nactors = [\"agent-*\"]\n";
const UNREVIEWED: &str = "{method: agent, by: agent-7, date: 2026-12-16}";

fn run(model: &Path, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(model).arg("-m").arg(model).args(args).output().expect("spawn syscribe");
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned(), out.status.code().unwrap_or(-1))
}

fn ok(model: &Path, args: &[&str]) -> String {
    let (out, err, code) = run(model, args);
    assert_eq!(code, 0, "{args:?}\n{out}\n{err}");
    out
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn edit(root: &Path, rel: &str, from: &str, to: &str) {
    let s = read(root, rel);
    assert!(s.contains(from), "`{from}` not in {rel}:\n{s}");
    write(root, rel, &s.replacen(from, to, 1));
}

fn findings(model: &Path, code: &str) -> Vec<String> {
    let (out, _, _) = run(model, &["validate"]);
    out.lines().filter(|l| l.starts_with(&format!("| {code} |"))).map(str::to_string).collect()
}

fn requirement(id: &str) -> String {
    format!("---\ntype: Requirement\nid: {id}\nname: \"Requirement {id}\"\nstatus: approved\nreqDomain: software\nreqClass: system\n---\n\nThe system shall do {id}.\n")
}

/// The annotated-source anchor, with `extra` frontmatter.
fn firmware_anchor(extra: &str) -> String {
    format!("---\ntype: Package\nname: Firmware\nannotationFormat: c-linecomment\nmarker: '//\\s*@syscribe\\b'\ninclude: [\"**/*.c\"]\n{extra}---\n\nAnnotated C.\n")
}

/// The SysML v2 submodel anchor, with `extra` frontmatter.
fn sub_anchor(extra: &str) -> String {
    format!("---\ntype: Package\nname: Sub\nsysmlSubmodel: true\n{extra}---\n\nSysML.\n")
}

fn unreviewed(qname: &str, target: &str) -> String {
    format!("elementLinkProvenance:\n  \"{qname}\":\n    {target}: {UNREVIEWED}\n")
}

/// An annotated-source element `Firmware::Ctl` satisfying `REQ-AN-001` and a SysML v2 element `Sub::P::Rotor`
/// satisfying `REQ-SY-001`, both links recorded on their anchors as asserted by an agent and not reviewed; a native
/// `Probe` links to the `Sub` anchor (so a write to it must not make that link suspect).
fn fixture(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe-lpfl-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, ".syscribe.toml", CONFIG);
    write(&root, "_index.md", "---\ntype: Package\nname: Fx\n---\n\nRoot.\n");
    for id in ["REQ-AN-001", "REQ-SY-001"] {
        write(&root, &format!("Requirements/{id}.md"), &requirement(id));
    }
    write(&root, "Firmware/_index.md", &firmware_anchor(&unreviewed("Firmware::Ctl", "REQ-AN-001")));
    write(
        &root,
        "Firmware/ctrl.c",
        "#include <stdint.h>\n\n// @syscribe\n// type: Part\n// name: Ctl\n// domain: software\n// satisfies: [REQ-AN-001]\n// doc: The controller.\n\nvoid ctl_set(uint32_t v) {\n    (void)v;\n}\n",
    );
    write(&root, "Sub/_index.md", &sub_anchor(&unreviewed("Sub::P::Rotor", "REQ-SY-001")));
    write(&root, "Sub/S.sysml", "package P {\n    part def Rotor {\n        doc /* The rotor. */\n        satisfy 'REQ-SY-001';\n    }\n}\n");
    write(&root, "Probe.md", "---\ntype: PartDef\nname: Probe\nsubsets: [Sub]\n---\n\nA native element linking to the anchor.\n");
    root
}

/// The `link-review list --all --json` entry of the link `src -> tgt`.
fn listed(model: &Path, src: &str, tgt: &str) -> Value {
    let v: Value = serde_json::from_str(&ok(model, &["link-review", "list", "--all", "--json"])).unwrap();
    v["links"].as_array().unwrap().iter().find(|l| l["sourceQname"] == src && l["target"] == tgt).cloned().unwrap_or(Value::Null)
}

fn w300_for(model: &Path, req: &str) -> usize {
    findings(model, "W300").iter().filter(|l| l.contains(req)).count()
}

#[test]
fn the_anchor_entry_is_read_and_withholds_credit() {
    let m = fixture("read");
    for (src, tgt) in [("Firmware::Ctl", "REQ-AN-001"), ("Sub::P::Rotor", "REQ-SY-001")] {
        let l = listed(&m, src, tgt);
        assert_eq!(l["state"], "unreviewed", "{src}: {l}");
        assert_eq!(l["provenance"]["by"], "agent-7", "{l}");
        assert_eq!(w300_for(&m, tgt), 1, "an unreviewed link gives no credit: {:?}", findings(&m, "W300"));
    }
    for c in ["W047", "W097", "E332", "W330", "W090"] {
        assert!(findings(&m, c).is_empty(), "{c}: {:?}", findings(&m, c));
    }
    // `show` reads it there too
    assert!(ok(&m, &["show", "Firmware::Ctl"]).contains("| REQ-AN-001 | unreviewed | agent by agent-7"));
}

#[test]
fn a_person_accepts_and_the_review_lands_on_the_anchor_and_counts() {
    let m = fixture("accept");
    let (c_before, sysml_before) = (read(&m, "Firmware/ctrl.c"), read(&m, "Sub/S.sysml"));
    ok(&m, &["suspect", "accept", "Probe", "Sub"]);
    for (src, tgt, anchor) in [("Firmware::Ctl", "REQ-AN-001", "Firmware/_index.md"), ("Sub::P::Rotor", "REQ-SY-001", "Sub/_index.md")] {
        let out = ok(&m, &["link-review", "accept", src, tgt, "--by", "alice", "--as-human"]);
        assert!(out.contains(&format!("-> {tgt}: reviewed by alice, baselined")) && out.contains(anchor), "{out}");
        let a = read(&m, anchor);
        let at = a.find("elementLinkProvenance:").expect(&a);
        let block = &a[at..];
        assert!(block.contains(src) && block.contains("reviewedBy: alice") && block.contains("by: agent-7") && block.contains("method: agent"), "{a}");
        assert!(!a.contains("\nlinkProvenance:"), "nothing on the anchor's own linkProvenance:\n{a}");
        assert!(a.contains("elementBaselines:"), "the review baselined the target on the anchor too:\n{a}");
        assert_eq!(listed(&m, src, tgt)["state"], "reviewed");
        assert_eq!(w300_for(&m, tgt), 0, "{:?}", findings(&m, "W300"));
    }
    assert_eq!(read(&m, "Firmware/ctrl.c"), c_before, "the source file is untouched");
    assert_eq!(read(&m, "Sub/S.sysml"), sysml_before, "the .sysml file is untouched");
    // elementLinkProvenance is outside the projection: the anchor's new keys did not make `Probe subsets Sub` suspect
    assert!(findings(&m, "W090").is_empty(), "{:?}", findings(&m, "W090"));
    for c in ["W047", "W097", "E332", "W330", "W331"] {
        assert!(findings(&m, c).is_empty(), "{c}: {:?}", findings(&m, c));
    }
}

#[test]
fn an_agent_cannot_review_or_lift_a_review_through_the_cli() {
    let m = fixture("cli");
    let before = (read(&m, "Firmware/_index.md"), read(&m, "Sub/_index.md"));
    for (src, tgt) in [("Firmware::Ctl", "REQ-AN-001"), ("Sub::P::Rotor", "REQ-SY-001")] {
        for args in [
            &["link-review", "accept", src, tgt, "--by", "agent-3"][..],
            &["link-review", "accept", src, tgt, "--by", "agent-3", "--as-human"],
            // the write guard: relabelling an agent's link as a person's lifts its need for review
            &["link-review", "record", src, tgt, "--method", "manual", "--by", "agent-3"],
            &["link-review", "record", src, tgt, "--method", "manual", "--by", "agent-3", "--dry-run"],
        ] {
            let (out, err, code) = run(&m, args);
            assert_eq!(code, 1, "{args:?}\n{out}\n{err}");
        }
    }
    assert_eq!((read(&m, "Firmware/_index.md"), read(&m, "Sub/_index.md")), before);
    // An agent may still record its own assertion; it lands on the anchor.
    ok(&m, &["link-review", "record", "Firmware::Ctl", "REQ-AN-001", "--by", "agent-3"]);
    let a = read(&m, "Firmware/_index.md");
    assert!(a.contains("by: agent-3") && a.contains("method: agent") && !a.contains("reviewedBy"), "{a}");
    assert_eq!(listed(&m, "Firmware::Ctl", "REQ-AN-001")["state"], "unreviewed");
}

#[test]
fn an_agent_cannot_review_through_mcp() {
    let m = fixture("mcp");
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let listed = mcp.call_tool("link_review_list", json!({}));
    assert!(listed.to_string().contains("Firmware::Ctl") && listed.to_string().contains("Sub::P::Rotor"), "both are unreviewed: {listed}");
    let review = json!({"method": "agent", "by": "agent-7", "reviewedBy": "alice", "reviewedAt": "2026-12-17"});
    for (anchor, src, tgt, file) in [("Firmware", "Firmware::Ctl", "REQ-AN-001", "Firmware/_index.md"), ("Sub", "Sub::P::Rotor", "REQ-SY-001", "Sub/_index.md"), ("Sub", "Sub::P::Ghost", "REQ-SY-001", "Sub/_index.md")] {
        let before = read(&m, file);
        let fields = json!({"elementLinkProvenance": {src: {tgt: review.clone()}}});
        let r = mcp.call_tool("update_element", json!({"ref": anchor, "fields": fields, "dry_run": false}));
        assert!(r.to_string().contains("link review"), "{src}: {r}");
        assert_eq!(read(&m, file), before, "{src}: nothing written");
        // nor may it relabel the agent's link as a person's
        let r = mcp.call_tool("update_element", json!({"ref": anchor, "fields": {"elementLinkProvenance": {src: {tgt: {"method": "manual"}}}}, "dry_run": false}));
        if src != "Sub::P::Ghost" {
            assert!(r.to_string().contains("link review"), "{src}: {r}");
        }
    }
    assert!(!read(&m, "Firmware/_index.md").contains("reviewedBy") && !read(&m, "Sub/_index.md").contains("reviewedBy"));
}

#[test]
fn misplaced_malformed_and_stale_entries_are_reported() {
    let m = fixture("checks");
    // a review written in the element's own source does not count
    edit(&m, "Firmware/ctrl.c", "// doc: The controller.", "// linkProvenance: {REQ-AN-001: {method: agent, reviewedBy: alice}}\n// doc: The controller.");
    write(&m, "Firmware/_index.md", &firmware_anchor(""));
    let w331 = findings(&m, "W331");
    assert!(w331.iter().any(|l| l.contains("Firmware::Ctl -> REQ-AN-001") && l.contains("own source")), "{w331:?}");
    assert_eq!(w300_for(&m, "REQ-AN-001"), 1, "{:?}", findings(&m, "W300"));
    // an entry for a target the element does not link to, a malformed one, and a renamed element
    write(
        &m,
        "Sub/_index.md",
        &sub_anchor("elementLinkProvenance:\n  \"Sub::P::Rotor\":\n    REQ-SY-001: {method: guess}\n    REQ-AN-001: {method: manual}\n  \"Sub::P::Gone\":\n    REQ-SY-001: {method: manual}\n"),
    );
    assert!(findings(&m, "E332").iter().any(|l| l.contains("Sub/_index.md") && l.contains("Sub::P::Rotor") && l.contains("guess")), "{:?}", findings(&m, "E332"));
    assert!(findings(&m, "W330").iter().any(|l| l.contains("Sub/_index.md") && l.contains("REQ-AN-001")), "{:?}", findings(&m, "W330"));
    let w097 = findings(&m, "W097");
    assert!(w097.len() == 1 && w097[0].contains("elementLinkProvenance") && w097[0].contains("Sub::P::Gone"), "{w097:?}");
    // on an ordinary package it is an unrecognized field
    edit(&m, "_index.md", "name: Fx\n", "name: Fx\nelementLinkProvenance:\n  Probe:\n    Sub: {method: manual}\n");
    assert!(findings(&m, "W047").iter().any(|l| l.contains("elementLinkProvenance")), "{:?}", findings(&m, "W047"));
}
