//! TC-TRS-REQIFIMP-001 / GH #241; TC-TRS-OVERLAY-011/012 (ADR-SYS-OVERLAY-001 phase 4: importing into an
//! `importedFrom:` package, and `--adopt`).

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn dir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let d = std::env::temp_dir().join(format!("syscribe-reqifimp-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(d.join("model/Requirements")).unwrap();
    std::fs::write(d.join("model/.syscribe.toml"), "[ids.prefixes]\nRequirement = [\"STK\"]\n").unwrap();
    std::fs::write(d.join("model/_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    std::fs::write(d.join("model/Requirements/_index.md"), "---\ntype: Package\nname: Requirements\n---\n").unwrap();
    d
}

const OEM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<REQ-IF xmlns="http://www.omg.org/spec/ReqIF/20110401/reqif.xsd" xmlns:xhtml="http://www.w3.org/1999/xhtml">
<CORE-CONTENT><REQ-IF-CONTENT>
<SPEC-TYPES>
 <SPEC-OBJECT-TYPE IDENTIFIER="T-REQ" LONG-NAME="Requirement"><SPEC-ATTRIBUTES>
  <ATTRIBUTE-DEFINITION-STRING IDENTIFIER="A-ID" LONG-NAME="ReqIF.ForeignID"/>
  <ATTRIBUTE-DEFINITION-STRING IDENTIFIER="A-NAME" LONG-NAME="ReqIF.Name"/>
  <ATTRIBUTE-DEFINITION-XHTML IDENTIFIER="A-TEXT" LONG-NAME="ReqIF.Text"/>
 </SPEC-ATTRIBUTES></SPEC-OBJECT-TYPE>
 <SPEC-OBJECT-TYPE IDENTIFIER="T-FOLDER" LONG-NAME="Package"/>
</SPEC-TYPES>
<SPEC-OBJECTS>
 <SPEC-OBJECT IDENTIFIER="so-1" LONG-NAME="so-1"><TYPE><SPEC-OBJECT-TYPE-REF>T-REQ</SPEC-OBJECT-TYPE-REF></TYPE><VALUES>
  <ATTRIBUTE-VALUE-STRING THE-VALUE="OEM-0042"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-ID</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>
  <ATTRIBUTE-VALUE-STRING THE-VALUE="Boot time &amp; splash"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-NAME</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>
  <ATTRIBUTE-VALUE-XHTML><DEFINITION><ATTRIBUTE-DEFINITION-XHTML-REF>A-TEXT</ATTRIBUTE-DEFINITION-XHTML-REF></DEFINITION><THE-VALUE><xhtml:div><xhtml:p>The cluster shall show the splash within 2 s.</xhtml:p><xhtml:p>Applies &lt; 85 C.</xhtml:p></xhtml:div></THE-VALUE></ATTRIBUTE-VALUE-XHTML>
 </VALUES></SPEC-OBJECT>
 <SPEC-OBJECT IDENTIFIER="so-2" LONG-NAME="so-2"><TYPE><SPEC-OBJECT-TYPE-REF>T-REQ</SPEC-OBJECT-TYPE-REF></TYPE><VALUES>
  <ATTRIBUTE-VALUE-STRING THE-VALUE="OEM-0043"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-ID</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>
  <ATTRIBUTE-VALUE-STRING THE-VALUE="Telltales"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-NAME</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>
 </VALUES></SPEC-OBJECT>
 <SPEC-OBJECT IDENTIFIER="so-folder" LONG-NAME="Chapter 1"><TYPE><SPEC-OBJECT-TYPE-REF>T-FOLDER</SPEC-OBJECT-TYPE-REF></TYPE><VALUES/></SPEC-OBJECT>
</SPEC-OBJECTS>
</REQ-IF-CONTENT></CORE-CONTENT></REQ-IF>"#;

fn write_oem(d: &Path, text: &str) -> String {
    let p = d.join("oem.reqif");
    std::fs::write(&p, text).unwrap();
    p.to_string_lossy().into_owned()
}

fn run(d: &Path, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(d.join("model")).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

fn read(d: &Path, rel: &str) -> String {
    std::fs::read_to_string(d.join("model").join(rel)).unwrap()
}

#[test]
fn objects_become_draft_requirements_with_the_oem_id_in_extref() {
    let d = dir();
    let f = write_oem(&d, OEM);
    let (o, c) = run(&d, &["import-reqif", &f, "--id-prefix", "STK-DC"]);
    assert_eq!(c, 0, "{o}");
    let r = read(&d, "Requirements/STK-DC-001.md");
    assert!(r.contains("id: STK-DC-001") && r.contains("type: Requirement") && r.contains("status: draft"), "{r}");
    assert!(r.contains("reqif:OEM-0042"), "{r}");
    assert!(r.contains("Boot time & splash"), "{r}");
    assert!(r.contains("The cluster shall show the splash within 2 s.\n\nApplies < 85 C."), "{r}");
    assert!(r.contains("reqClass: stakeholder") && r.contains("reqDomain: system"), "{r}");
    assert!(read(&d, "Requirements/STK-DC-002.md").contains("Telltales"));
    assert!(!d.join("model/Requirements/STK-DC-003.md").exists(), "folder object must not import");
    // the imported model validates without errors
    let (v, _) = run(&d, &["validate"]);
    assert!(!v.contains("| E"), "{v}");
}

#[test]
fn reimport_is_idempotent_and_update_rewrites_only_name_and_body() {
    let d = dir();
    let f = write_oem(&d, OEM);
    run(&d, &["import-reqif", &f, "--id-prefix", "STK-DC"]);
    let before = read(&d, "Requirements/STK-DC-001.md");
    let (o, c) = run(&d, &["import-reqif", &f, "--id-prefix", "STK-DC"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("exists") && !d.join("model/Requirements/STK-DC-003.md").exists(), "{o}");
    assert_eq!(before, read(&d, "Requirements/STK-DC-001.md"));
    // hand-edit a field, then re-import a changed text with --update
    let edited = before.replace("status: draft", "status: review");
    std::fs::write(d.join("model/Requirements/STK-DC-001.md"), &edited).unwrap();
    let f2 = write_oem(&d, &OEM.replace("within 2 s", "within 1.5 s"));
    let (o, c) = run(&d, &["import-reqif", &f2, "--id-prefix", "STK-DC", "--update"]);
    assert_eq!(c, 0, "{o}");
    let after = read(&d, "Requirements/STK-DC-001.md");
    assert!(after.contains("within 1.5 s") && after.contains("status: review"), "{after}");
    assert!(o.contains("updated"), "{o}");
}

#[test]
fn dry_run_writes_nothing_and_bad_input_exits_one() {
    let d = dir();
    let f = write_oem(&d, OEM);
    let (o, c) = run(&d, &["import-reqif", &f, "--dry-run"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("would create") && o.contains("OEM-0042"), "{o}");
    assert!(!d.join("model/Requirements/REQ-IMP-001.md").exists());
    let bad = write_oem(&d, "<REQ-IF><oops></REQ-IF>");
    assert_eq!(run(&d, &["import-reqif", &bad]).1, 1);
    let empty = write_oem(&d, "<REQ-IF xmlns=\"x\"><CORE-CONTENT/></REQ-IF>");
    assert_eq!(run(&d, &["import-reqif", &empty]).1, 1);
    assert_eq!(run(&d, &["import-reqif"]).1, 1);
    assert_eq!(run(&d, &["import-reqif", "/no/such/file.reqif"]).1, 1);
}

#[test]
fn an_export_reqif_file_imports_back() {
    let d = dir();
    // source model with two requirements
    let src = d.join("src");
    std::fs::create_dir_all(src.join("Requirements")).unwrap();
    std::fs::write(src.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    std::fs::write(src.join("Requirements/_index.md"), "---\ntype: Package\nname: Requirements\n---\n").unwrap();
    for (id, name) in [("REQ-RT-001", "First"), ("REQ-RT-002", "Second")] {
        std::fs::write(src.join(format!("Requirements/{id}.md")), format!("---\nid: {id}\ntype: Requirement\nname: \"{name}\"\nstatus: approved\nreqDomain: software\nreqClass: system\n---\n\nThe system shall do {name}.\n")).unwrap();
    }
    let out = d.join("out.reqif");
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&src).args(["export-reqif", "--output"]).arg(d.join("out")).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let produced = if out.exists() { out } else { d.join("out.reqif") };
    let (o, c) = run(&d, &["import-reqif", produced.to_str().unwrap(), "--id-prefix", "STK-RT"]);
    assert_eq!(c, 0, "{o}");
    assert!(read(&d, "Requirements/STK-RT-001.md").contains("The system shall do First."));
    assert!(read(&d, "Requirements/STK-RT-001.md").contains("reqif:REQ-RT-001"));
    assert!(d.join("model/Requirements/STK-RT-002.md").exists());
}

#[test]
fn duplicate_ids_in_a_file_are_skipped_and_enriched_bodies_survive_update() {
    let d = dir();
    let dup = OEM.replace("OEM-0043", "OEM-0042");
    let f = write_oem(&d, &dup);
    let (o, c) = run(&d, &["import-reqif", &f, "--id-prefix", "STK-DC"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("duplicate identifier 'OEM-0042'"), "{o}");
    assert!(!d.join("model/Requirements/STK-DC-002.md").exists(), "{o}");
    // enrich the body by hand, then re-import with changed text and a new name
    let p = d.join("model/Requirements/STK-DC-001.md");
    let t = std::fs::read_to_string(&p).unwrap() + "\n## Rationale\n\nKept by hand.\n";
    std::fs::write(&p, &t).unwrap();
    let f2 = write_oem(&d, &OEM.replace("Boot time &amp; splash", "Boot time"));
    let (o, c) = run(&d, &["import-reqif", &f2, "--id-prefix", "STK-DC", "--update"]);
    assert_eq!(c, 0, "{o}");
    let after = std::fs::read_to_string(&p).unwrap();
    assert!(after.contains("name: Boot time\n") && after.contains("Kept by hand."), "{after}");
    assert!(o.contains("body kept"), "{o}");
}

#[test]
fn a_bad_class_or_prefix_fails_before_anything_is_written_even_in_a_dry_run() {
    let d = dir();
    let f = write_oem(&d, OEM);
    assert_eq!(run(&d, &["import-reqif", &f, "--class", "bogus"]).1, 1);
    let (o, c) = run(&d, &["import-reqif", &f, "--id-prefix", "NOPE", "--dry-run"]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("ids.prefixes"), "{o}");
    assert_eq!(std::fs::read_dir(d.join("model/Requirements")).unwrap().count(), 1);
}

#[test]
fn importing_an_export_onto_its_own_model_creates_nothing() {
    let d = dir();
    for (id, name) in [("REQ-RT-001", "First"), ("REQ-RT-002", "Second")] {
        std::fs::write(d.join(format!("model/Requirements/{id}.md")), format!("---\nid: {id}\ntype: Requirement\nname: \"{name}\"\nstatus: approved\nreqDomain: software\nreqClass: system\n---\n\nThe system shall do {name}.\n")).unwrap();
    }
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(d.join("model")).args(["export-reqif", "--output"]).arg(d.join("out")).output().unwrap();
    assert!(o.status.success());
    let (o, c) = run(&d, &["import-reqif", d.join("out.reqif").to_str().unwrap()]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("Created 0"), "{o}");
}

// ── TC-TRS-OVERLAY-011: import-reqif into an imported package ───────────────────────────────────────────

/// A model with only a root package; `--into Imported` creates the imported package.
fn bare() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let d = std::env::temp_dir().join(format!("syscribe-reqifov-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("model")).unwrap();
    std::fs::write(d.join("model/_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    d
}

/// The OEM document with numeric foreign ids 4521 (REQ-IMP-001) and 4522 (REQ-IMP-002), both with text.
fn oem_num() -> String {
    OEM.replace("OEM-0042", "4521").replace("OEM-0043", "4522").replace(
        "<ATTRIBUTE-VALUE-STRING THE-VALUE=\"Telltales\"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-NAME</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>",
        "<ATTRIBUTE-VALUE-STRING THE-VALUE=\"Telltales\"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-NAME</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>\n  <ATTRIBUTE-VALUE-XHTML><DEFINITION><ATTRIBUTE-DEFINITION-XHTML-REF>A-TEXT</ATTRIBUTE-DEFINITION-XHTML-REF></DEFINITION><THE-VALUE><xhtml:div><xhtml:p>The cluster shall show telltales.</xhtml:p></xhtml:div></THE-VALUE></ATTRIBUTE-VALUE-XHTML>",
    )
}

/// `oem_num()` without the object 4522.
fn without_4522(doc: &str) -> String {
    let i = doc.find("<SPEC-OBJECT IDENTIFIER=\"so-2\"").unwrap();
    let j = i + doc[i..].find("</SPEC-OBJECT>").unwrap() + "</SPEC-OBJECT>".len();
    format!("{}{}", &doc[..i], &doc[j..])
}

/// The top-level frontmatter keys of a file, in written order.
fn keys(text: &str) -> Vec<String> {
    let yaml = text.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).map(|(y, _)| y).unwrap_or("");
    let m: serde_yaml::Mapping = serde_yaml::from_str(yaml).unwrap();
    m.keys().filter_map(|k| k.as_str().map(str::to_string)).collect()
}

/// The body of a file (after the closing `---`), trimmed.
fn body(text: &str) -> String {
    syscribe_model::frontmatter::split_frontmatter(text).1.trim().to_string()
}

/// `validate --json` findings as `(code, file relative to the model root)`.
fn findings(d: &Path) -> Vec<(String, String, String)> {
    let (out, _) = run(d, &["validate", "--json"]);
    let start = out.find('[').unwrap_or_else(|| panic!("no JSON in: {out}"));
    let v: serde_json::Value = serde_json::from_str(&out[start..=out.rfind(']').unwrap()]).unwrap_or_else(|e| panic!("{e}: {out}"));
    let root = d.join("model").display().to_string();
    v.as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let file = f["file"].as_str().unwrap_or("");
            let rel = file.strip_prefix(&root).map(|r| r.trim_start_matches('/')).unwrap_or(file).to_string();
            (f["code"].as_str().unwrap().to_string(), rel, f["message"].as_str().unwrap_or("").to_string())
        })
        .collect()
}

/// The current `baseHash` of an imported element, as the walker computes it.
fn base_hash(d: &Path, id: &str) -> String {
    let elems = syscribe_model::walker::walk_model(&d.join("model")).unwrap();
    let e = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some(id)).expect("element");
    e.imported.as_ref().expect("imported").base_hash.clone()
}

/// Every file of the model, by path relative to the model root.
fn snapshot(d: &Path) -> BTreeMap<String, String> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.insert(p.strip_prefix(root).unwrap().display().to_string(), std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(&d.join("model"), &d.join("model"), &mut out);
    out
}

#[test]
fn tc_overlay_011_a_first_import_creates_an_imported_package_with_seeded_overlays() {
    let d = bare();
    let f = write_oem(&d, &oem_num());
    let (o, c) = run(&d, &["import-reqif", &f, "--into", "Imported", "--class", "system", "--domain", "software"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("created package Imported (importedFrom: reqif)"), "{o}");
    let index = read(&d, "Imported/_index.md");
    assert!(index.contains("importedFrom: reqif"), "{index}");
    for (id, ext) in [("REQ-IMP-001", "4521"), ("REQ-IMP-002", "4522")] {
        let base = read(&d, &format!("Imported/{id}.md"));
        // only source-owned fields, origin included
        assert_eq!(keys(&base), ["type", "id", "name", "extRef", "origin"], "{base}");
        assert!(base.contains(&format!("reqif:{ext}")) && base.contains("document: oem.reqif"), "{base}");
        let at = base.lines().find_map(|l| l.trim().strip_prefix("importedAt: ")).expect("importedAt").trim_matches(['\'', '"']);
        assert!(at.len() == 20 && at.as_bytes()[10] == b'T' && at.ends_with('Z'), "RFC 3339 UTC: {at}");
        // the seeded overlay
        let ov = read(&d, &format!("Overlays/Imported/{id}.md"));
        assert_eq!(keys(&ov), ["type", "overlays", "baseHash", "status", "reqClass", "reqDomain"], "{ov}");
        for line in [format!("overlays: {id}"), "status: draft".into(), "reqClass: system".into(), "reqDomain: software".into()] {
            assert!(ov.contains(&line), "{line}: {ov}");
        }
        assert!(ov.contains(&format!("baseHash: {}", base_hash(&d, id))), "baseHash of the base just written: {ov}");
    }
    let (v, c) = run(&d, &["validate"]);
    assert_eq!(c, 0, "{v}");
    let (l, _) = run(&d, &["overlay", "list"]);
    assert_eq!(l.matches("current").count(), 2, "{l}");
    // a second import changes nothing
    let before = snapshot(&d);
    let (o, c) = run(&d, &["import-reqif", &f, "--into", "Imported", "--update"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("Created 0, updated 0, existing 2"), "{o}");
    assert_eq!(before, snapshot(&d));
}

#[test]
fn tc_overlay_011_reimport_of_a_changed_text_rewrites_the_base_only() {
    let d = bare();
    let f = write_oem(&d, &oem_num());
    assert_eq!(run(&d, &["import-reqif", &f, "--into", "Imported"]).1, 0);
    let (o, c) = run(&d, &["set", "REQ-IMP-001", "status=approved"]);
    assert_eq!(c, 0, "{o}");
    let overlay = read(&d, "Overlays/Imported/REQ-IMP-001.md");
    assert!(overlay.contains("status: approved"), "{overlay}");
    let f2 = write_oem(&d, &oem_num().replace("within 2 s", "within 1.5 s"));
    // without --update it is only reported
    let (o, c) = run(&d, &["import-reqif", &f2, "--into", "Imported"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("exists REQ-IMP-001 (4521) — text differs, use --update"), "{o}");
    let (o, c) = run(&d, &["import-reqif", &f2, "--into", "Imported", "--update"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("updated REQ-IMP-001 (4521) — base rewritten from the source") && o.contains("is now stale"), "{o}");
    let base = read(&d, "Imported/REQ-IMP-001.md");
    assert_eq!(keys(&base), ["type", "id", "name", "extRef", "origin"], "{base}");
    assert_eq!(body(&base), "The cluster shall show the splash within 1.5 s.\n\nApplies < 85 C.");
    assert_eq!(read(&d, "Overlays/Imported/REQ-IMP-001.md"), overlay, "the overlay is never touched");
    let f = findings(&d);
    assert!(f.iter().any(|(c, p, _)| c == "W570" && p == "Overlays/Imported/REQ-IMP-001.md"), "{f:?}");
    assert!(!d.join("model/Imported/REQ-IMP-003.md").exists(), "the id is kept");
}

#[test]
fn tc_overlay_011_a_base_edited_locally_is_fully_rewritten() {
    let d = bare();
    let f = write_oem(&d, &oem_num());
    assert_eq!(run(&d, &["import-reqif", &f, "--into", "Imported"]).1, 0);
    let p = d.join("model/Imported/REQ-IMP-002.md");
    let edited = std::fs::read_to_string(&p).unwrap().replace("type: Requirement\n", "type: Requirement\nstatus: approved\n") + "\n## Rationale\n\nAdded by hand.\n";
    std::fs::write(&p, edited).unwrap();
    let (o, c) = run(&d, &["import-reqif", &f, "--into", "Imported", "--update"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("updated REQ-IMP-002 (4522)"), "{o}");
    let base = std::fs::read_to_string(&p).unwrap();
    assert_eq!(body(&base), "The cluster shall show telltales.", "no partial rewrite, no preserved body: {base}");
    assert_eq!(keys(&base), ["type", "id", "name", "extRef", "origin"], "{base}");
}

#[test]
fn tc_overlay_011_an_object_removed_from_the_source_is_reported_pruned_and_its_id_never_reused() {
    let d = bare();
    let f = write_oem(&d, &oem_num());
    assert_eq!(run(&d, &["import-reqif", &f, "--into", "Imported"]).1, 0);
    let f2 = write_oem(&d, &without_4522(&oem_num()));
    let (o, c) = run(&d, &["import-reqif", &f2, "--into", "Imported", "--update"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("missing in source REQ-IMP-002 (4522)"), "{o}");
    assert!(d.join("model/Imported/REQ-IMP-002.md").exists(), "reported, kept");
    // a dry run of --prune deletes nothing
    let before = snapshot(&d);
    let (o, c) = run(&d, &["import-reqif", &f2, "--into", "Imported", "--prune", "--dry-run"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("would prune REQ-IMP-002"), "{o}");
    assert_eq!(before, snapshot(&d));
    let overlay = read(&d, "Overlays/Imported/REQ-IMP-002.md");
    let (o, c) = run(&d, &["import-reqif", &f2, "--into", "Imported", "--prune"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("pruned REQ-IMP-002 (4522)") && o.contains("Missing in source 1, pruned 1."), "{o}");
    assert!(!d.join("model/Imported/REQ-IMP-002.md").exists());
    assert_eq!(read(&d, "Overlays/Imported/REQ-IMP-002.md"), overlay, "the overlay is left in place");
    let fs = findings(&d);
    assert!(fs.iter().any(|(c, p, _)| c == "E570" && p == "Overlays/Imported/REQ-IMP-002.md"), "{fs:?}");
    // the pruned id — the highest — is never reused
    let (n, c) = run(&d, &["next-id", "REQ-IMP"]);
    assert_eq!((n.trim(), c), ("REQ-IMP-003", 0));
    let f3 = write_oem(&d, &oem_num().replace("4522", "4530"));
    let (o, c) = run(&d, &["import-reqif", &f3, "--into", "Imported"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("created REQ-IMP-003 (4530)"), "{o}");
    assert!(!d.join("model/Imported/REQ-IMP-002.md").exists());
    let (n, _) = run(&d, &["next-id", "REQ-IMP"]);
    assert_eq!(n.trim(), "REQ-IMP-004");
}

#[test]
fn tc_overlay_011_prune_is_refused_on_a_native_package() {
    let d = dir();
    let f = write_oem(&d, OEM);
    let before = snapshot(&d);
    let (o, c) = run(&d, &["import-reqif", &f, "--prune"]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("--prune applies only to an imported package"), "{o}");
    assert_eq!(before, snapshot(&d));
}

#[test]
fn tc_overlay_011_the_extref_join_is_scoped_to_the_imported_package() {
    let d = bare();
    let doc = |text: &str| OEM.replace("OEM-0042", "100").replace("The cluster shall show the splash within 2 s.", text);
    let a = write_oem(&d, &doc("Document A shall apply."));
    assert_eq!(run(&d, &["import-reqif", &a, "--into", "ImportedA"]).1, 0);
    let b = d.join("b.reqif");
    std::fs::write(&b, doc("Document B shall apply.")).unwrap();
    let (o, c) = run(&d, &["import-reqif", b.to_str().unwrap(), "--into", "ImportedB"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("created REQ-IMP-003 (100)"), "a foreign id of another imported package is not joined: {o}");
    // both re-imported with changed text, each into its own package
    let a2 = write_oem(&d, &doc("Document A shall apply twice."));
    std::fs::write(&b, doc("Document B shall apply twice.")).unwrap();
    assert_eq!(run(&d, &["import-reqif", &a2, "--into", "ImportedA", "--update"]).1, 0);
    let (o, c) = run(&d, &["import-reqif", b.to_str().unwrap(), "--into", "ImportedB", "--update"]);
    assert_eq!(c, 0, "{o}");
    assert!(read(&d, "ImportedA/REQ-IMP-001.md").contains("Document A shall apply twice."));
    assert!(read(&d, "ImportedB/REQ-IMP-003.md").contains("Document B shall apply twice."));
    // the other object, absent from neither document, is no "missing in source" either
    assert!(!o.contains("missing in source"), "{o}");
}

#[test]
fn tc_overlay_011_importing_into_a_non_imported_package_matches_the_pre_feature_golden_output() {
    // Golden files recorded with the import-reqif of commit a8a30a5f (before phase 4).
    let g = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reqif_import/legacy");
    let golden = |rel: &str| std::fs::read_to_string(g.join(rel)).unwrap();
    let d = bare();
    std::fs::create_dir_all(d.join("model/Legacy")).unwrap();
    std::fs::write(d.join("model/Legacy/_index.md"), "---\ntype: Package\nname: Legacy\n---\n").unwrap();
    let f = write_oem(&d, OEM);
    let (o, c) = run(&d, &["import-reqif", &f, "--into", "Legacy", "--class", "system", "--domain", "software"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(o.replace(&f, "<FILE>"), golden("step1/stdout.txt"));
    for id in ["REQ-IMP-001", "REQ-IMP-002"] {
        assert_eq!(read(&d, &format!("Legacy/{id}.md")), golden(&format!("step1/{id}.md")), "{id}");
    }
    // local edits, then --update (name and body only, enriched body kept)
    let p1 = d.join("model/Legacy/REQ-IMP-001.md");
    std::fs::write(&p1, std::fs::read_to_string(&p1).unwrap().replace("status: draft", "status: approved")).unwrap();
    let p2 = d.join("model/Legacy/REQ-IMP-002.md");
    std::fs::write(&p2, std::fs::read_to_string(&p2).unwrap() + "\n## Rationale\n\nKept.\n").unwrap();
    let f2 = write_oem(&d, &OEM.replace("within 2 s", "within 1.5 s").replace("Telltales", "Telltale lamps"));
    let (o, c) = run(&d, &["import-reqif", &f2, "--into", "Legacy", "--update"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(o.replace(&f2, "<FILE>"), golden("step2/stdout.txt"));
    for id in ["REQ-IMP-001", "REQ-IMP-002"] {
        assert_eq!(read(&d, &format!("Legacy/{id}.md")), golden(&format!("step2/{id}.md")), "{id}");
    }
    assert!(!d.join("model/Overlays").exists(), "no overlay outside an imported package");
}

// ── TC-TRS-OVERLAY-012: --adopt ──────────────────────────────────────────────────────────────────────────

/// Package `Legacy` imported with the pre-overlay `import-reqif`, then edited locally: REQ-IMP-001 gains
/// `appliesWhen`, `derivedFrom`, `breakdownAdr` and `status: approved`; REQ-IMP-002's body gains a heading.
fn legacy() -> PathBuf {
    let d = bare();
    let m = d.join("model");
    std::fs::create_dir_all(m.join("Legacy")).unwrap();
    std::fs::write(m.join("Legacy/_index.md"), "---\ntype: Package\nname: Legacy\ntags: [oem]\n---\n\nThe OEM requirements.\n").unwrap();
    std::fs::create_dir_all(m.join("Features")).unwrap();
    std::fs::write(m.join("Features/FA.md"), "---\ntype: FeatureDef\nid: FEAT-FA\nname: FA\n---\n").unwrap();
    std::fs::create_dir_all(m.join("Stakeholder")).unwrap();
    std::fs::write(
        m.join("Stakeholder/REQ-STK-001.md"),
        "---\ntype: Requirement\nid: REQ-STK-001\nname: Boot\nstatus: approved\nreqClass: stakeholder\nreqDomain: system\n---\n\nThe vehicle shall boot.\n",
    )
    .unwrap();
    std::fs::create_dir_all(m.join("Decisions")).unwrap();
    std::fs::write(m.join("Decisions/ADR-SYS-001.md"), "---\ntype: ADR\nid: ADR-SYS-001\nname: Breakdown\nstatus: accepted\n---\n\nBreak it down.\n").unwrap();
    let f = write_oem(&d, OEM);
    let (o, c) = run(&d, &["import-reqif", &f, "--into", "Legacy", "--class", "system", "--domain", "software"]);
    assert_eq!(c, 0, "{o}");
    let p1 = m.join("Legacy/REQ-IMP-001.md");
    let t = std::fs::read_to_string(&p1).unwrap().replace(
        "status: draft\n",
        "status: approved\nappliesWhen: FEAT-FA\nderivedFrom:\n- REQ-STK-001\nbreakdownAdr: ADR-SYS-001\n",
    );
    std::fs::write(&p1, t).unwrap();
    let p2 = m.join("Legacy/REQ-IMP-002.md");
    std::fs::write(&p2, std::fs::read_to_string(&p2).unwrap() + "\n## Rationale\n\nKept locally.\n").unwrap();
    d
}

/// MCP `get_element` of `id`, without what adoption adds (provenance) or must change (the content hash).
fn get_element(mcp: &mut common::Mcp, id: &str) -> serde_json::Value {
    let mut v = mcp.call_tool("get_element", serde_json::json!({"ref": id, "detail": true}));
    let o = v.as_object_mut().unwrap();
    for k in ["contentHash", "imported", "overlay", "fieldOrigins", "localNotes"] {
        o.remove(k);
    }
    v
}

/// Findings as `(code, message)` — file paths aside, and without the phase-1 re-import hint that a source-content
/// finding of an imported element carries (ADR-SYS-OVERLAY-001 point 7).
fn findings_by_message(d: &Path, label: &str) -> Vec<(String, String)> {
    let hint = format!(" — fix in {label} and re-import");
    let mut v: Vec<(String, String)> = findings(d).into_iter().map(|(c, _, m)| (c, m.replace(&hint, ""))).collect();
    v.sort();
    v
}

#[test]
fn tc_overlay_012_dry_run_lists_the_plan_and_writes_nothing() {
    let d = legacy();
    let before = snapshot(&d);
    let (o, c) = run(&d, &["import-reqif", "--adopt", "Legacy", "--dry-run"]);
    assert_eq!(c, 0, "{o}");
    let line = |file: &str| o.lines().find(|l| l.contains(file) && l.starts_with("would move")).unwrap_or_else(|| panic!("{file}: {o}")).to_string();
    let l1 = line("Legacy/REQ-IMP-001.md");
    assert!(l1.contains("reqClass, reqDomain, status, appliesWhen, derivedFrom, breakdownAdr") && !l1.contains("body copied"), "{l1}");
    let l2 = line("Legacy/REQ-IMP-002.md");
    assert!(l2.contains("reqClass, reqDomain, status") && l2.ends_with("body copied to local notes"), "{l2}");
    assert!(line("Legacy/_index.md").contains("tags"), "{o}");
    assert!(o.contains("would set importedFrom: reqif on"), "{o}");
    assert_eq!(before, snapshot(&d), "a dry run writes nothing");
}

#[test]
fn tc_overlay_012_adopt_splits_each_file_without_changing_the_merged_model() {
    let d = legacy();
    let findings_before = findings_by_message(&d, "dng");
    let mut mcp = common::Mcp::start(&d.join("model"));
    mcp.initialize();
    let before: Vec<serde_json::Value> = ["REQ-IMP-001", "REQ-IMP-002"].iter().map(|id| get_element(&mut mcp, id)).collect();
    drop(mcp);
    let base_before = read(&d, "Legacy/REQ-IMP-001.md");

    let (o, c) = run(&d, &["import-reqif", "--adopt", "Legacy", "--label", "dng"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("Adopted Legacy: 3 overlay(s)") && o.contains("1 body(ies) copied"), "{o}");
    assert!(o.lines().any(|l| l.trim().ends_with("Legacy/REQ-IMP-002.md") && l.starts_with("  ")), "lists the copied body: {o}");
    assert!(read(&d, "Legacy/_index.md").contains("importedFrom: dng"));
    // each base keeps exactly its source-owned content, written lines and body unchanged
    let base = read(&d, "Legacy/REQ-IMP-001.md");
    assert_eq!(keys(&base), ["type", "extRef", "id", "name"], "{base}");
    assert_eq!(body(&base), body(&base_before));
    assert!(base_before.contains(&base[..base.find("---\n\n").unwrap()].replace("---\n", "")), "kept lines are verbatim");
    // each overlay holds the moved fields and a current baseHash
    let ov = read(&d, "Overlays/Legacy/REQ-IMP-001.md");
    assert_eq!(keys(&ov), ["type", "overlays", "baseHash", "reqClass", "reqDomain", "status", "appliesWhen", "derivedFrom", "breakdownAdr"], "{ov}");
    assert!(ov.contains(&format!("baseHash: {}", base_hash(&d, "REQ-IMP-001"))), "{ov}");
    let pkg = read(&d, "Overlays/Legacy/_index.md");
    assert!(pkg.contains("overlays: Legacy") && pkg.contains("tags: [oem]"), "{pkg}");
    let (l, _) = run(&d, &["overlay", "list"]);
    assert_eq!(l.matches("current").count(), 3, "{l}");
    // the merged elements are what they were
    let mut mcp = common::Mcp::start(&d.join("model"));
    mcp.initialize();
    for (id, b) in ["REQ-IMP-001", "REQ-IMP-002"].iter().zip(&before) {
        assert_eq!(&get_element(&mut mcp, id), b, "{id}");
    }
    let after = findings_by_message(&d, "dng");
    assert_eq!(after, findings_before);
    assert!(!after.iter().any(|(c, _)| c == "E574"), "{after:?}");
}

#[test]
fn tc_overlay_012_an_enriched_body_survives_the_next_update() {
    let d = legacy();
    assert_eq!(run(&d, &["import-reqif", "--adopt", "Legacy"]).1, 0);
    let ov = read(&d, "Overlays/Legacy/REQ-IMP-002.md");
    assert_eq!(body(&ov), "No text in the ReqIF source.\n\n## Rationale\n\nKept locally.", "{ov}");
    let f = write_oem(&d, OEM);
    let (o, c) = run(&d, &["import-reqif", &f, "--into", "Legacy", "--update"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(body(&read(&d, "Legacy/REQ-IMP-002.md")), "No text in the ReqIF source.");
    assert_eq!(read(&d, "Overlays/Legacy/REQ-IMP-002.md"), ov, "the local notes still hold the extended body");
    // the rewritten bases carry no local field
    assert!(!findings(&d).iter().any(|(c, _, _)| c == "E574"));
}

#[test]
fn tc_overlay_012_adopt_is_refused_on_an_imported_package() {
    let d = legacy();
    assert_eq!(run(&d, &["import-reqif", "--adopt", "Legacy"]).1, 0);
    let before = snapshot(&d);
    let (o, c) = run(&d, &["import-reqif", "--adopt", "Legacy"]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("already imported"), "{o}");
    assert_eq!(before, snapshot(&d));
}

#[test]
fn tc_overlay_012_adopt_is_refused_when_an_overlay_would_be_overwritten() {
    let d = legacy();
    let ov = d.join("model/Overlays/Legacy/REQ-IMP-001.md");
    std::fs::create_dir_all(ov.parent().unwrap()).unwrap();
    std::fs::write(&ov, "---\ntype: Overlay\noverlays: REQ-IMP-001\ntags: [mine]\n---\n").unwrap();
    let before = snapshot(&d);
    let (o, c) = run(&d, &["import-reqif", "--adopt", "Legacy"]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("an overlay of REQ-IMP-001 already exists"), "{o}");
    assert_eq!(before, snapshot(&d), "nothing written");
    // an overlay elsewhere that names the id is refused the same way
    std::fs::remove_file(&ov).unwrap();
    std::fs::write(d.join("model/Overlays/Legacy/Mine.md"), "---\ntype: Overlay\noverlays: REQ-IMP-002\n---\n").unwrap();
    let before = snapshot(&d);
    let (o, c) = run(&d, &["import-reqif", "--adopt", "Legacy"]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("an overlay already names REQ-IMP-002"), "{o}");
    assert_eq!(before, snapshot(&d));
}

#[test]
fn tc_overlay_012_adopt_commits_with_by() {
    let d = legacy();
    let git = |args: &[&str]| {
        let o = Command::new("git").arg("-C").arg(&d).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "t@example.invalid"]);
    git(&["config", "user.name", "T"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "init"]);
    let (o, c) = run(&d, &["import-reqif", "--adopt", "Legacy", "--by", "alice", "--commit"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("Committed"), "{o}");
    assert_eq!(git(&["status", "--porcelain", "--", "model"]).trim(), "", "every written file is committed");
    assert!(git(&["log", "-1", "--format=%an"]).trim() == "alice");
}
