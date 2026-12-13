//! TC-TRS-OVERLAY-015 — imported requirements with local overlays, end to end (ADR-SYS-OVERLAY-001,
//! REQ-TRS-OVERLAY-000).
//!
//! One git-backed temporary model, driven through the CLI only: import a ReqIF document into an
//! `importedFrom:` package, annotate an imported requirement locally (applies-when, derivedFrom,
//! breakdownAdr, status) and verify and satisfy it from native elements, re-import a changed text
//! (the overlay is untouched but stale, `W570`), review and accept it, and finally prune a requirement
//! the source dropped (its overlay dangles, `E570`).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Fx {
    dir: PathBuf,
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Fx {
    fn new() -> Fx {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("syscribe-overlay-e2e-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Fx { dir }
    }

    fn model(&self) -> PathBuf {
        self.dir.join("model")
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    /// `syscribe -m model <args>` → (stdout + stderr, exit code).
    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe"))
            .current_dir(&self.dir)
            .arg("-m")
            .arg(self.model())
            .args(args)
            .output()
            .unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
    }

    /// Run and require exit 0.
    fn ok(&self, args: &[&str]) -> String {
        let (out, code) = self.run(args);
        assert_eq!(code, 0, "syscribe {args:?} exited {code}:\n{out}");
        out
    }

    fn git(&self, args: &[&str]) {
        let o = Command::new("git").arg("-C").arg(&self.dir).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }

    fn commit(&self, msg: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", msg]);
    }

    /// `validate --json [extra]` as `(code, file relative to the model root, message)`, and the exit code.
    fn findings(&self, extra: &[&str]) -> (Vec<(String, String, String)>, i32) {
        let mut args = vec!["validate", "--json"];
        args.extend_from_slice(extra);
        let (out, code) = self.run(&args);
        let start = out.find('[').unwrap_or_else(|| panic!("no JSON in: {out}"));
        let end = out.rfind(']').unwrap();
        let v: serde_json::Value = serde_json::from_str(&out[start..=end]).unwrap_or_else(|e| panic!("{e}: {out}"));
        let root = self.model().display().to_string();
        let f = v
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let file = f["file"].as_str().unwrap_or("");
                let rel = file.strip_prefix(&root).map(|r| r.trim_start_matches('/')).unwrap_or(file);
                (f["code"].as_str().unwrap_or("").to_string(), rel.to_string(), f["message"].as_str().unwrap_or("").to_string())
            })
            .collect();
        (f, code)
    }
}

/// A ReqIF document with one requirement object per `(foreign id, name, text)`.
fn reqif(objects: &[(&str, &str, &str)]) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<REQ-IF xmlns="http://www.omg.org/spec/ReqIF/20110401/reqif.xsd" xmlns:xhtml="http://www.w3.org/1999/xhtml">
<CORE-CONTENT><REQ-IF-CONTENT>
<SPEC-TYPES>
 <SPEC-OBJECT-TYPE IDENTIFIER="T-REQ" LONG-NAME="Requirement"><SPEC-ATTRIBUTES>
  <ATTRIBUTE-DEFINITION-STRING IDENTIFIER="A-ID" LONG-NAME="ReqIF.ForeignID"/>
  <ATTRIBUTE-DEFINITION-STRING IDENTIFIER="A-NAME" LONG-NAME="ReqIF.Name"/>
  <ATTRIBUTE-DEFINITION-XHTML IDENTIFIER="A-TEXT" LONG-NAME="ReqIF.Text"/>
 </SPEC-ATTRIBUTES></SPEC-OBJECT-TYPE>
</SPEC-TYPES>
<SPEC-OBJECTS>
"#,
    );
    for (i, (fid, name, text)) in objects.iter().enumerate() {
        out.push_str(&format!(
            r#" <SPEC-OBJECT IDENTIFIER="so-{i}" LONG-NAME="so-{i}"><TYPE><SPEC-OBJECT-TYPE-REF>T-REQ</SPEC-OBJECT-TYPE-REF></TYPE><VALUES>
  <ATTRIBUTE-VALUE-STRING THE-VALUE="{fid}"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-ID</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>
  <ATTRIBUTE-VALUE-STRING THE-VALUE="{name}"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-NAME</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>
  <ATTRIBUTE-VALUE-XHTML><DEFINITION><ATTRIBUTE-DEFINITION-XHTML-REF>A-TEXT</ATTRIBUTE-DEFINITION-XHTML-REF></DEFINITION><THE-VALUE><xhtml:div><xhtml:p>{text}</xhtml:p></xhtml:div></THE-VALUE></ATTRIBUTE-VALUE-XHTML>
 </VALUES></SPEC-OBJECT>
"#
        ));
    }
    out.push_str("</SPEC-OBJECTS>\n</REQ-IF-CONTENT></CORE-CONTENT></REQ-IF>\n");
    out
}

const BOOT_V1: &str = "The cluster shall show the speed telltale within 2 s of ignition on.";
const BOOT_V2: &str = "The cluster shall show the speed telltale within 1.5 s of ignition on.";
const TELLTALES: &str = "The cluster shall show the mandatory telltales.";

const OV_001: &str = "Overlays/Imported/REQ-IMP-001.md";

/// The native half of the model: feature FEAT-FA, configuration CONF-VA selecting it, an accepted
/// ADR-OEM-001 and the stakeholder requirement REQ-STK-001.
fn native_model(fx: &Fx) {
    fx.write("model/_index.md", "---\ntype: Package\nname: Root\n---\n\nEnd-to-end overlay model.\n");
    fx.write("model/Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nFeature model.\n");
    fx.write("model/Features/FeatureA.md", "---\ntype: FeatureDef\nid: FEAT-FA\nname: FeatureA\ngroupKind: optional\n---\n\nFeature A.\n");
    fx.write("model/Configurations/_index.md", "---\ntype: Package\nname: Configurations\n---\n\nVariants.\n");
    fx.write(
        "model/Configurations/CONF-VA.md",
        "---\ntype: Configuration\nid: CONF-VA\nname: Variant A\nstatus: approved\nfeatureModel: Features\nfeatures:\n  FEAT-FA: true\n---\n\nVariant A.\n",
    );
    fx.write("model/Decisions/_index.md", "---\ntype: Package\nname: Decisions\n---\n\nDecisions.\n");
    fx.write(
        "model/Decisions/ADR-OEM-001.md",
        "---\ntype: ADR\nid: ADR-OEM-001\nname: Break the stakeholder need down into the OEM requirements\nstatus: accepted\n---\n\n## Context\n\nC.\n\n## Decision\n\nD.\n\n## Consequences\n\nE.\n",
    );
    fx.write("model/Stakeholder/_index.md", "---\ntype: Package\nname: Stakeholder\n---\n\nStakeholder needs.\n");
    fx.write(
        "model/Stakeholder/REQ-STK-001.md",
        "---\ntype: Requirement\nid: REQ-STK-001\nname: The driver sees the speed at once\nstatus: draft\nreqClass: stakeholder\nreqDomain: system\n---\n\nThe driver shall see the vehicle speed as soon as the vehicle is started.\n",
    );
}

#[test]
fn tc015_import_annotate_reimport_review_and_prune() {
    let fx = Fx::new();
    fx.git(&["init", "-q", "-b", "main"]);
    fx.git(&["config", "user.email", "t@example.invalid"]);
    fx.git(&["config", "user.name", "T"]);
    fx.git(&["config", "commit.gpgsign", "false"]);
    native_model(&fx);
    fx.write("oem-v1.reqif", &reqif(&[("OEM-1", "Boot time", BOOT_V1), ("OEM-2", "Telltales", TELLTALES)]));
    fx.write("oem-v2.reqif", &reqif(&[("OEM-1", "Boot time", BOOT_V2), ("OEM-2", "Telltales", TELLTALES)]));
    fx.write("oem-v3.reqif", &reqif(&[("OEM-2", "Telltales", TELLTALES)]));
    fx.commit("native model");

    // ── Import v1: base files, seeded draft overlays, a clean model ─────────────
    let out = fx.ok(&["import-reqif", "oem-v1.reqif", "--into", "Imported"]);
    assert!(out.contains("created package Imported (importedFrom: reqif)"), "{out}");
    assert!(fx.read("model/Imported/_index.md").contains("importedFrom: reqif"));
    for id in ["REQ-IMP-001", "REQ-IMP-002"] {
        let base = fx.read(&format!("model/Imported/{id}.md"));
        assert!(!base.contains("status:"), "a base file holds no local field: {base}");
        let ov = fx.read(&format!("model/Overlays/Imported/{id}.md"));
        assert!(ov.contains(&format!("overlays: {id}")) && ov.contains("baseHash: blake3:") && ov.contains("status: draft"), "{ov}");
        let (show, _) = fx.run(&["show", id]);
        assert!(show.contains("| **status** | draft"), "every imported requirement is draft: {show}");
    }
    let (v, code) = fx.run(&["validate"]);
    assert_eq!(code, 0, "{v}");
    fx.commit("import v1");

    // ── Annotate REQ-IMP-001 locally, through the CLI ───────────────────────────
    fx.ok(&["applies-when", "REQ-IMP-001", "--set", "FEAT-FA"]);
    // `set` refuses an edit that introduces an error, so the ADR goes in before the derivation (E310).
    fx.ok(&["set", "REQ-IMP-001", "breakdownAdr=ADR-OEM-001"]);
    fx.ok(&["set", "REQ-IMP-001", "derivedFrom.add", "REQ-STK-001"]);
    fx.ok(&["set", "REQ-IMP-001", "status=approved"]);
    let base_v1 = fx.read("model/Imported/REQ-IMP-001.md");
    assert!(base_v1.contains(BOOT_V1) && !base_v1.contains("appliesWhen") && !base_v1.contains("approved"), "base untouched: {base_v1}");
    let ov = fx.read(&format!("model/{OV_001}"));
    for line in ["appliesWhen: FEAT-FA", "breakdownAdr: ADR-OEM-001", "REQ-STK-001", "status: approved"] {
        assert!(ov.contains(line), "{line} not in the overlay: {ov}");
    }

    // An active L2 TestCase verifies it and a PartDef satisfies it.
    fx.write("model/Tests/_index.md", "---\ntype: Package\nname: Tests\n---\n\nTests.\n");
    fx.write(
        "model/Tests/TC-IMP-001.md",
        "---\ntype: TestCase\nid: TC-IMP-001\nname: Boot time is met\nstatus: active\ntestLevel: L2\nappliesWhen: FEAT-FA\nverifies:\n  - REQ-IMP-001\n---\n\n```gherkin\nFeature: Boot\n\n  Scenario: Speed telltale after ignition on\n    Given the cluster is off\n    When ignition is switched on\n    Then the speed telltale is shown in time\n```\n",
    );
    fx.write("model/Architecture/_index.md", "---\ntype: Package\nname: Architecture\n---\n\nArchitecture.\n");
    fx.write(
        "model/Architecture/DisplayController.md",
        "---\ntype: PartDef\nname: DisplayController\ndomain: software\nappliesWhen: FEAT-FA\nsatisfies:\n  - REQ-IMP-001\n---\n\nDisplay controller.\n",
    );

    let (f, code) = fx.findings(&["--config", "CONF-VA"]);
    assert_eq!(code, 0, "validate --config CONF-VA: {f:?}");
    let on_imp = |code: &str| f.iter().any(|(c, p, m)| c == code && (m.contains("REQ-IMP-001") || p.ends_with("REQ-IMP-001.md")));
    assert!(!on_imp("W002") && !on_imp("W300"), "no W002/W300 on REQ-IMP-001: {f:?}");
    assert!(!f.iter().any(|(c, _, _)| c.starts_with('E')), "{f:?}");

    let trace = fx.ok(&["trace", "REQ-STK-001"]);
    let children = &trace[trace.find("## Derived children").unwrap_or_else(|| panic!("{trace}"))..];
    assert!(children.lines().take(6).any(|l| l.contains("REQ-IMP-001")), "REQ-IMP-001 is a derived child: {trace}");

    let (out, code) = fx.run(&["set", "REQ-IMP-001", "name=Mine"]);
    assert_eq!(code, 1, "a source-owned field is refused: {out}");
    assert!(out.contains("source-owned") && out.contains("re-import"), "{out}");
    assert_eq!(fx.read("model/Imported/REQ-IMP-001.md"), base_v1, "the refused write left the base alone");
    fx.commit("annotate REQ-IMP-001");

    // ── Re-import v2: REQ-IMP-001's text changed ────────────────────────────────
    let ov_before = fx.read(&format!("model/{OV_001}"));
    let out = fx.ok(&["import-reqif", "oem-v2.reqif", "--into", "Imported", "--update"]);
    assert!(out.contains("REQ-IMP-001") && out.contains("stale"), "{out}");
    assert!(fx.read("model/Imported/REQ-IMP-001.md").contains(BOOT_V2), "the base is rewritten from the source");
    assert_eq!(fx.read(&format!("model/{OV_001}")), ov_before, "the overlay of REQ-IMP-001 is unchanged");

    let (f, code) = fx.findings(&["--deny", "W570"]);
    assert_eq!(code, 2, "validate --deny W570 trips the gate: {f:?}");
    assert!(f.iter().any(|(c, p, _)| c == "W570" && p == OV_001), "W570 names the overlay of REQ-IMP-001: {f:?}");
    let (v, code) = fx.run(&["validate", "--deny", "W570"]);
    assert_eq!(code, 2, "{v}");
    assert!(v.contains("W570") && v.contains(OV_001), "{v}");

    let show = fx.ok(&["overlay", "show", "REQ-IMP-001"]);
    assert!(show.contains("stale"), "{show}");
    assert!(show.contains(&format!("-{BOOT_V1}")) && show.contains(&format!("+{BOOT_V2}")), "the diff of the text change: {show}");

    fx.ok(&["overlay", "accept", "REQ-IMP-001"]);
    let (v, code) = fx.run(&["validate", "--deny", "W570"]);
    assert_eq!(code, 0, "accepted: {v}");
    let (f, code) = fx.findings(&["--config", "CONF-VA"]);
    assert_eq!(code, 0, "{f:?}");
    fx.commit("re-import v2, reviewed");

    // ── v3 drops REQ-IMP-001; --prune deletes its base and leaves the overlay dangling ──
    let out = fx.ok(&["import-reqif", "oem-v3.reqif", "--into", "Imported", "--update", "--prune"]);
    assert!(out.contains("REQ-IMP-001"), "{out}");
    assert!(!fx.model().join("Imported/REQ-IMP-001.md").exists(), "the base is pruned");
    assert!(fx.model().join(OV_001).exists(), "the overlay is kept for a person to decide");
    assert!(Path::new(&fx.model().join("Imported/REQ-IMP-002.md")).exists());
    let (f, code) = fx.findings(&[]);
    assert_eq!(code, 1, "{f:?}");
    assert!(f.iter().any(|(c, p, m)| c == "E570" && p == OV_001 && m.contains("REQ-IMP-001")), "E570 on the overlay: {f:?}");
}
