//! Imported read-only requirements with local overlays — phase 1 (ADR-SYS-OVERLAY-001,
//! REQ-TRS-OVERLAY-001..007, TC-TRS-OVERLAY-001..007).
//!
//! Each test builds a temp model with an `importedFrom: reqif` package `Imported`
//! (base files `REQ-IMP-001`, nested `Imported::Sub::REQ-IMP-002`) and overlays under
//! `Overlays/`, runs the binary and inspects `validate --json`. Test names are
//! `tc<NNN>_<scenario>`. Phase 2 (write paths) and phase 3 (`overlay list|accept|show`,
//! provenance in `show`, `export-html` and MCP `get_element`) follow below; the web detail
//! panel is TC-TRS-OVERLAY-017, `crates/syscribe-server/tests/overlay_display.rs`. Phase 5 (discoverability,
//! TC-TRS-OVERLAY-014) closes the file; the end-to-end TC-TRS-OVERLAY-015 is `overlay_lifecycle.rs`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Fx {
    dir: PathBuf,
}

const BASE_001: &str = "---\ntype: Requirement\nid: REQ-IMP-001\nname: Boot time\nextRef: reqif:OEM-1\n---\n\nThe system shall boot within 2 s.\n";
const BASE_002: &str = "---\ntype: Requirement\nid: REQ-IMP-002\nname: Telltales\nextRef: reqif:OEM-2\n---\n\nThe system shall show telltales.\n";

impl Fx {
    /// A model with an imported package (label `label`) holding two base requirements.
    fn with_label(label: &str) -> Fx {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("syscribe-overlay-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        let fx = Fx { dir };
        fx.write("_index.md", "---\ntype: Package\nname: Root\n---\n");
        fx.write("Imported/_index.md", &format!("---\ntype: Package\nname: Imported\nimportedFrom: {label}\n---\n\nRequirements from the OEM specification.\n"));
        fx.write("Imported/Sub/_index.md", "---\ntype: Package\nname: Sub\n---\n");
        fx.write("Imported/REQ-IMP-001.md", BASE_001);
        fx.write("Imported/Sub/REQ-IMP-002.md", BASE_002);
        fx
    }

    fn new() -> Fx {
        Fx::with_label("reqif")
    }

    fn model(&self) -> PathBuf {
        self.dir.join("model")
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.model().join(rel)
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.path(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap()
    }

    fn remove(&self, rel: &str) {
        std::fs::remove_file(self.path(rel)).unwrap();
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(self.model()).args(args).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
    }

    fn git(&self, args: &[&str]) {
        let o = Command::new("git").arg("-C").arg(&self.dir).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }

    fn git_init(&self) {
        self.git(&["init", "-q", "-b", "main"]);
        self.git(&["config", "user.email", "t@example.invalid"]);
        self.git(&["config", "user.name", "T"]);
        self.git(&["config", "commit.gpgsign", "false"]);
    }

    fn commit(&self, msg: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", msg]);
    }

    /// `validate --json [extra]` as `(code, file relative to the model root, message)`.
    fn findings_with(&self, extra: &[&str]) -> Vec<(String, String, String)> {
        let mut args = vec!["validate", "--json"];
        args.extend_from_slice(extra);
        let (out, _) = self.run(&args);
        let start = out.find('[').unwrap_or_else(|| panic!("no JSON in: {out}"));
        let end = out.rfind(']').unwrap();
        let v: serde_json::Value = serde_json::from_str(&out[start..=end]).unwrap_or_else(|e| panic!("{e}: {out}"));
        let root = self.model().display().to_string();
        v.as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let file = f["file"].as_str().unwrap_or("");
                let rel = file.strip_prefix(&root).map(|r| r.trim_start_matches('/')).unwrap_or(file);
                (f["code"].as_str().unwrap_or("").to_string(), rel.to_string(), f["message"].as_str().unwrap_or("").to_string())
            })
            .collect()
    }

    fn findings(&self) -> Vec<(String, String, String)> {
        self.findings_with(&[])
    }

    /// The current `baseHash` of an imported element, as Syscribe computes it.
    fn base_hash(&self, id: &str) -> String {
        let elems = syscribe_model::walker::walk_model(&self.model()).unwrap();
        let e = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some(id)).expect("element");
        e.imported.as_ref().expect("imported").base_hash.clone()
    }

    /// Write `Overlays/Imported/REQ-IMP-001.md` with `fields` and a current `baseHash`.
    fn baselined_overlay(&self, fields: &str) {
        let h = self.base_hash("REQ-IMP-001");
        self.write("Overlays/Imported/REQ-IMP-001.md", &format!("---\ntype: Overlay\noverlays: REQ-IMP-001\nbaseHash: {h}\n{fields}---\n"));
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

type F = Vec<(String, String, String)>;

fn has(f: &F, code: &str, file: &str) -> bool {
    f.iter().any(|(c, p, _)| c == code && p == file)
}

fn on(f: &F, file: &str) -> Vec<String> {
    f.iter().filter(|(_, p, _)| p == file).map(|(c, _, m)| format!("{c}: {m}")).collect()
}

fn codes(f: &F, code: &str) -> Vec<String> {
    f.iter().filter(|(c, _, _)| c == code).map(|(_, p, m)| format!("{p}: {m}")).collect()
}

fn overlay_codes(f: &F) -> Vec<String> {
    f.iter().filter(|(c, _, _)| c.starts_with("E57") || c.starts_with("W57")).map(|(c, p, m)| format!("{c} {p}: {m}")).collect()
}

const OV_001: &str = "Overlays/Imported/REQ-IMP-001.md";
const BASE_001_PATH: &str = "Imported/REQ-IMP-001.md";

// ── TC-TRS-OVERLAY-001 ────────────────────────────────────────────────────────

#[test]
fn tc001_label_is_provenance_only() {
    let a = Fx::with_label("reqif");
    let b = Fx::with_label("dng");
    for fx in [&a, &b] {
        fx.write("Imported/REQ-IMP-003.md", "---\ntype: Requirement\nid: REQ-IMP-003\nname: Empty\nstatus: approved\n---\n");
        fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\nstatus: approved\n---\n");
    }
    let norm = |f: F, label: &str| -> F {
        f.into_iter()
            .map(|(c, p, m)| {
                let m = m.replace(&format!("importedFrom: {label}"), "importedFrom: LABEL").replace(&format!("fix in {label} "), "fix in LABEL ");
                (c, p, m)
            })
            .collect()
    };
    let fa = norm(a.findings(), "reqif");
    let fb = norm(b.findings(), "dng");
    assert!(fa.iter().any(|(_, _, m)| m.contains("LABEL")), "{fa:?}");
    assert!(!fa.is_empty());
    assert_eq!(fa, fb);
}

#[test]
fn tc001_imported_from_on_a_non_package_is_w047() {
    let fx = Fx::new();
    fx.write("Native/Widget.md", "---\ntype: PartDef\nname: Widget\nimportedFrom: reqif\n---\n\nA widget.\n");
    let f = fx.findings();
    assert!(codes(&f, "W047").iter().any(|m| m.starts_with("Native/Widget.md") && m.contains("'importedFrom'")), "{f:?}");
    // …and not on the imported package itself
    assert!(!has(&f, "W047", "Imported/_index.md"), "{f:?}");
}

#[test]
fn tc001_empty_label_is_w572_and_the_subtree_is_not_imported() {
    let fx = Fx::with_label("\"\"");
    fx.write("Imported/REQ-IMP-001.md", "---\ntype: Requirement\nid: REQ-IMP-001\nname: Boot time\nstatus: draft\n---\n\nThe system shall boot within 2 s.\n");
    let f = fx.findings();
    assert!(has(&f, "W572", "Imported/_index.md"), "{f:?}");
    assert!(!has(&f, "W047", "Imported/_index.md"), "{f:?}");
    // not imported: a local field in a member file is no E574
    assert!(codes(&f, "E574").is_empty(), "{f:?}");
    let (o, c) = fx.run(&["set", "REQ-IMP-001", "name=x"]);
    assert_eq!(c, 0, "{o}");
    assert!(fx.read(BASE_001_PATH).contains("name: x"), "{}", fx.read(BASE_001_PATH));
}

#[test]
fn tc001_a_model_without_the_feature_is_unchanged() {
    // The repository's own model uses neither `importedFrom:` nor `type: Overlay`
    // (its overlay ADR/requirements only mention them in prose): no overlay code fires,
    // and no element of it carries import provenance.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../model");
    let elems = syscribe_model::walker::walk_model(&root).unwrap();
    assert!(elems.iter().all(|e| e.imported.is_none()));
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&root).args(["validate", "--json"]).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    for code in ["E570", "E571", "E572", "E573", "E574", "W570", "W571", "W572"] {
        assert!(!out.contains(&format!("\"{code}\"")), "{code} in model/ validate");
    }
}

// ── TC-TRS-OVERLAY-002 ────────────────────────────────────────────────────────

#[test]
fn tc002_a_base_with_only_source_owned_fields_is_clean() {
    let fx = Fx::new();
    fx.write(
        BASE_001_PATH,
        "---\ntype: Requirement\nid: REQ-IMP-001\nname: Boot time\nextRef: reqif:OEM-1\nsourceStatus: Approved\norigin:\n  document: oem.reqif\n  importedAt: \"2026-01-01T10:00:00Z\"\n---\n\nThe system shall boot within 2 s.\n",
    );
    let f = fx.findings();
    // W005 (orphan) is an ordinary modelling advisory, not about the base's fields.
    let on_base: Vec<_> = on(&f, BASE_001_PATH).into_iter().filter(|m| !m.starts_with("W005")).collect();
    assert!(on_base.is_empty(), "{on_base:?}");
}

#[test]
fn tc002_a_local_field_in_a_base_file_is_e574() {
    for (field, name) in [
        ("status: approved", "status"),
        ("appliesWhen: FEAT-A", "appliesWhen"),
        ("reqDomain: software", "reqDomain"),
        ("traceBaselines: {}", "traceBaselines"),
    ] {
        let fx = Fx::new();
        fx.write(BASE_001_PATH, &BASE_001.replacen("extRef: reqif:OEM-1\n", &format!("extRef: reqif:OEM-1\n{field}\n"), 1));
        let f = fx.findings();
        let e = codes(&f, "E574");
        assert_eq!(e.len(), 1, "{field}: {f:?}");
        assert!(e[0].starts_with(BASE_001_PATH), "{e:?}");
        assert!(e[0].contains(&format!("'{name}'")), "{e:?}");
        assert!(e[0].contains("overlay") && e[0].contains("import-reqif --adopt"), "{e:?}");
    }
}

#[test]
fn tc002_a_malformed_origin_block_is_w572() {
    for origin in ["\"a string\"", "{document: d, hash: abc}", "{document: 42}"] {
        let fx = Fx::new();
        fx.write(BASE_001_PATH, &BASE_001.replacen("extRef: reqif:OEM-1\n", &format!("extRef: reqif:OEM-1\norigin: {origin}\n"), 1));
        let f = fx.findings();
        let w = codes(&f, "W572");
        assert_eq!(w.len(), 1, "{origin}: {f:?}");
        assert!(w[0].starts_with(BASE_001_PATH) && w[0].contains("origin"), "{w:?}");
        assert!(!has(&f, "W047", BASE_001_PATH), "{f:?}");
    }
}

#[test]
fn tc002_origin_values_are_not_checked() {
    let fx = Fx::new();
    fx.write(BASE_001_PATH, &BASE_001.replacen("extRef: reqif:OEM-1\n", "extRef: reqif:OEM-1\norigin: {importedAt: yesterday}\n", 1));
    let f = fx.findings();
    let on_base: Vec<_> = on(&f, BASE_001_PATH).into_iter().filter(|m| !m.starts_with("W005")).collect();
    assert!(on_base.is_empty(), "{on_base:?}");
}

#[test]
fn tc002_restamping_origin_and_changing_source_status_never_raises_w090() {
    let fx = Fx::new();
    let base = |stamp: &str, st: &str| {
        BASE_001.replacen("extRef: reqif:OEM-1\n", &format!("extRef: reqif:OEM-1\nsourceStatus: {st}\norigin: {{importedAt: \"{stamp}\"}}\n"), 1)
    };
    fx.write(BASE_001_PATH, &base("2026-01-01", "Draft"));
    // the projection hash of REQ-IMP-001 as `suspect accept` would store it
    let elems = syscribe_model::walker::walk_model(&fx.model()).unwrap();
    let target = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-IMP-001")).unwrap();
    let h = syscribe_model::suspect::projection_hash(target);
    fx.write(
        "Tests/TC-IMP-001.md",
        &format!("---\ntype: TestCase\nid: TC-IMP-001\nname: Boot\nstatus: active\ntestLevel: L2\nverifies: [REQ-IMP-001]\ntraceBaselines:\n  REQ-IMP-001: {h}\n---\n\nChecks boot.\n"),
    );
    assert!(codes(&fx.findings(), "W090").is_empty());
    fx.write(BASE_001_PATH, &base("2026-02-02", "Approved"));
    let f = fx.findings();
    assert!(codes(&f, "W090").is_empty(), "{f:?}");
    // control: a real body change does go suspect
    fx.write(BASE_001_PATH, &base("2026-02-02", "Approved").replace("2 s", "3 s"));
    assert_eq!(codes(&fx.findings(), "W090").len(), 1);
}

#[test]
fn tc002_a_package_base_may_carry_imported_from_name_and_a_body() {
    let fx = Fx::new();
    let f = fx.findings();
    assert!(!has(&f, "E574", "Imported/_index.md"), "{f:?}");
    assert!(!has(&f, "E574", "Imported/Sub/_index.md"), "{f:?}");
}

// ── TC-TRS-OVERLAY-003 ────────────────────────────────────────────────────────

#[test]
fn tc003_an_overlay_attaches_to_an_imported_requirement_by_id() {
    let fx = Fx::new();
    fx.baselined_overlay("reqDomain: software\n");
    let f = fx.findings();
    assert!(overlay_codes(&f).is_empty(), "{f:?}");
}

#[test]
fn tc003_a_package_overlay_attaches_by_qualified_name() {
    let fx = Fx::new();
    fx.write("Overlays/Imported/_index.md", "---\ntype: Overlay\noverlays: Imported\ntags: [oem]\n---\n\nPackage notes.\n");
    let f = fx.findings();
    assert!(overlay_codes(&f).is_empty(), "{f:?}");
    let elems = syscribe_model::walker::walk_model(&fx.model()).unwrap();
    let pkg = elems.iter().find(|e| e.qualified_name == "Imported").unwrap();
    assert!(syscribe_model::overlay::overlay_path(pkg).is_some_and(|p| p.ends_with("Overlays/Imported/_index.md")));
    assert!(pkg.frontmatter.status.is_none(), "a package gets no injected status");
}

#[test]
fn tc003_missing_dangling_and_inexact_targets_are_e570() {
    let fx = Fx::new();
    fx.write("Overlays/a.md", "---\ntype: Overlay\noverlays: REQ-IMP-999\nstatus: approved\n---\n");
    fx.write("Overlays/b.md", "---\ntype: Overlay\nstatus: approved\n---\n");
    fx.write("Overlays/c.md", "---\ntype: Overlay\noverlays: Sub::REQ-IMP-002\nstatus: approved\n---\n");
    let f = fx.findings();
    for p in ["Overlays/a.md", "Overlays/b.md", "Overlays/c.md"] {
        assert!(has(&f, "E570", p), "{p}: {f:?}");
    }
    // none of them merged: REQ-IMP-002 is still a draft (no W300/W002 on it)
    assert!(!f.iter().any(|(c, _, m)| (c == "W300" || c == "W002") && m.contains("REQ-IMP-002")), "{f:?}");
}

#[test]
fn tc003_an_unsupported_target_is_e571() {
    let fx = Fx::new();
    fx.write("Native/REQ-NAT-001.md", "---\ntype: Requirement\nid: REQ-NAT-001\nname: Native\nstatus: draft\n---\n\nThe system shall be native.\n");
    fx.write("Imported/Widget.md", "---\ntype: PartDef\nname: Widget\n---\n\nA widget.\n");
    fx.write("Overlays/nat.md", "---\ntype: Overlay\noverlays: REQ-NAT-001\nreqDomain: software\n---\n");
    fx.write("Overlays/widget.md", "---\ntype: Overlay\noverlays: Imported::Widget\ntags: [x]\n---\n");
    let f = fx.findings();
    for p in ["Overlays/nat.md", "Overlays/widget.md"] {
        let e: Vec<_> = codes(&f, "E571").into_iter().filter(|m| m.starts_with(p)).collect();
        assert_eq!(e.len(), 1, "{p}: {f:?}");
        assert!(e[0].contains("Requirement and Package"), "{e:?}");
    }
    assert!(codes(&f, "E571").iter().any(|m| m.contains("edited directly")), "{f:?}");
}

#[test]
fn tc003_a_peer_requirement_target_is_e571() {
    let fx = Fx::new();
    // a peer repository with one requirement, mounted through [repos]
    let peer = fx.dir.join("peer/model");
    std::fs::create_dir_all(peer.join("Reqs")).unwrap();
    std::fs::write(peer.join("_index.md"), "---\ntype: Package\nname: PeerRoot\n---\n").unwrap();
    std::fs::write(peer.join("Reqs/_index.md"), "---\ntype: Package\nname: Reqs\n---\n").unwrap();
    std::fs::write(
        peer.join("Reqs/REQ-PEER-001.md"),
        "---\ntype: Requirement\nid: REQ-PEER-001\nname: Peer\nstatus: draft\n---\n\nThe peer shall exist.\n",
    )
    .unwrap();
    fx.write(".syscribe.toml", "[repos]\npeer = { path = \"../peer\", root = \"model/\" }\n");
    fx.write("Overlays/peer.md", "---\ntype: Overlay\noverlays: REQ-PEER-001\nappliesWhen: FEAT-A\n---\n");
    let f = fx.findings();
    let e: Vec<_> = codes(&f, "E571").into_iter().filter(|m| m.starts_with("Overlays/peer.md")).collect();
    assert_eq!(e.len(), 1, "{f:?}");
    assert!(e[0].contains("peer") && e[0].contains("Requirement and Package"), "{e:?}");
    assert!(!has(&f, "E570", "Overlays/peer.md"), "{f:?}");
}

#[test]
fn tc003_two_overlays_of_one_target_are_e573_and_neither_merges() {
    let fx = Fx::new();
    fx.write("Overlays/one.md", "---\ntype: Overlay\noverlays: REQ-IMP-001\nstatus: approved\nappliesWhen: FEAT-A\n---\n");
    fx.write("Overlays/two.md", "---\ntype: Overlay\noverlays: REQ-IMP-001\nreqDomain: software\n---\n");
    let f = fx.findings();
    let e = codes(&f, "E573");
    assert!(e.iter().any(|m| m.starts_with("Overlays/one.md") && m.contains("two.md")), "{e:?}");
    assert!(e.iter().any(|m| m.starts_with("Overlays/two.md") && m.contains("one.md")), "{e:?}");
    let elems = syscribe_model::walker::walk_model(&fx.model()).unwrap();
    let r = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-IMP-001")).unwrap();
    assert!(r.frontmatter.applies_when.is_none(), "no own gate");
    assert_eq!(r.frontmatter.status.as_deref(), Some("draft"));
    assert!(syscribe_model::overlay::overlay_path(r).is_none());
}

#[test]
fn tc003_an_overlay_inside_the_imported_subtree_is_w571() {
    let fx = Fx::new();
    fx.write("Imported/REQ-IMP-001-local.md", "---\ntype: Overlay\noverlays: REQ-IMP-001\nreqDomain: software\n---\n");
    let f = fx.findings();
    assert!(has(&f, "W571", "Imported/REQ-IMP-001-local.md"), "{f:?}");
    // it is an overlay, not a base file with local fields
    assert!(!has(&f, "E574", "Imported/REQ-IMP-001-local.md"), "{f:?}");
}

#[test]
fn tc003_an_overlay_is_not_an_element() {
    let fx = Fx::new();
    fx.baselined_overlay("reqDomain: software\n");
    let (list, _) = fx.run(&["list", "Requirement"]);
    assert!(!list.contains("Overlays"), "{list}");
    assert!(list.contains("Imported::REQ-IMP-001"), "{list}");
    let (find, _) = fx.run(&["find", "REQ-IMP-001"]);
    assert!(!find.contains("Overlays"), "{find}");
    let (ls, _) = fx.run(&["ls", "Overlays"]);
    assert!(!ls.contains("REQ-IMP-001"), "{ls}");
    let f = fx.findings();
    assert!(codes(&f, "E101").is_empty() && codes(&f, "E108").is_empty(), "{f:?}");
    let elems = syscribe_model::walker::walk_model(&fx.model()).unwrap();
    assert!(!elems.iter().any(|e| e.file_path.contains("Overlays")));
}

#[test]
fn tc003_moving_an_overlay_file_changes_nothing() {
    let fx = Fx::new();
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\nstatus: approved\nname: Local\n---\n");
    let before: Vec<_> = fx.findings().into_iter().map(|(c, p, m)| (c, p.replace(OV_001, "<ov>"), m)).collect();
    let text = fx.read(OV_001);
    fx.remove(OV_001);
    fx.write("Elsewhere/Notes/REQ-IMP-001.md", &text);
    let after: Vec<_> =
        fx.findings().into_iter().map(|(c, p, m)| (c, p.replace("Elsewhere/Notes/REQ-IMP-001.md", "<ov>"), m)).collect();
    assert!(before.iter().any(|(_, p, _)| p == "<ov>"), "{before:?}");
    assert_eq!(before, after);
}

// ── TC-TRS-OVERLAY-004 ────────────────────────────────────────────────────────

fn with_stakeholder_and_adr(fx: &Fx) {
    fx.write("Native/REQ-STK-001.md", "---\ntype: Requirement\nid: REQ-STK-001\nname: Stakeholder\nstatus: draft\n---\n\nThe stakeholder shall be served.\n");
    fx.write("Native/ADR-X-001.md", "---\ntype: ADR\nid: ADR-X-001\nname: Breakdown\nstatus: accepted\n---\n\n## Context\n\nc\n\n## Decision\n\nd\n");
}

#[test]
fn tc004_overlay_derivation_is_seen_by_reverse_indices() {
    let fx = Fx::new();
    with_stakeholder_and_adr(&fx);
    fx.baselined_overlay("derivedFrom: [REQ-STK-001]\nbreakdownAdr: ADR-X-001\n");
    let (t, c) = fx.run(&["trace", "REQ-STK-001"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("REQ-IMP-001"), "{t}");
    let f = fx.findings();
    assert!(codes(&f, "E310").is_empty(), "{f:?}");
}

#[test]
fn tc004_overlay_applies_when_takes_part_in_projection() {
    let fx = Fx::new();
    fx.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n");
    fx.write("Features/FeatA.md", "---\ntype: FeatureDef\nid: FEAT-FA\nname: FeatA\n---\n\nFeature A.\n");
    fx.write("Features/FeatB.md", "---\ntype: FeatureDef\nid: FEAT-FB\nname: FeatB\n---\n\nFeature B.\n");
    fx.write(
        "Configs/CONF-VB-001.md",
        "---\ntype: Configuration\nid: CONF-VB-001\nname: Only B\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::FeatA: false\n  Features::FeatB: true\n---\n\nB only.\n",
    );
    // approved and unsatisfied: W300 marks whether the requirement is in the variant
    fx.baselined_overlay("status: approved\nappliesWhen: Features::FeatA\n");
    let full = fx.findings();
    assert!(codes(&full, "W300").iter().any(|m| m.contains("REQ-IMP-001")), "{full:?}");
    let projected = fx.findings_with(&["--config", "CONF-VB-001"]);
    assert!(!projected.iter().any(|(_, _, m)| m.contains("REQ-IMP-001")), "{projected:?}");
    // the projection did run: the ungated imported requirement is still reported
    assert!(projected.iter().any(|(_, _, m)| m.contains("REQ-IMP-002")), "{projected:?}");
}

#[test]
fn tc004_an_imported_requirement_can_be_verified() {
    let fx = Fx::new();
    fx.baselined_overlay("status: approved\n");
    fx.write("Tests/TC-IMP-001.md", "---\ntype: TestCase\nid: TC-IMP-001\nname: Boot\nstatus: active\ntestLevel: L2\nverifies: [REQ-IMP-001]\n---\n\nChecks boot.\n");
    let f = fx.findings();
    assert!(!codes(&f, "W002").iter().any(|m| m.contains("REQ-IMP-001")), "{f:?}");
    let (t, _) = fx.run(&["trace", "REQ-IMP-001"]);
    assert!(t.contains("TC-IMP-001"), "{t}");
}

#[test]
fn tc004_an_overlay_cannot_change_a_source_owned_field() {
    let fx = Fx::new();
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\nname: Local name\nappliesWhen: FEAT-A\n---\n");
    let f = fx.findings();
    let e = codes(&f, "E572");
    assert_eq!(e.len(), 1, "{f:?}");
    assert!(e[0].starts_with(OV_001) && e[0].contains("'name'"), "{e:?}");
    let elems = syscribe_model::walker::walk_model(&fx.model()).unwrap();
    let r = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-IMP-001")).unwrap();
    assert_eq!(r.frontmatter.name.as_deref(), Some("Boot time"));
    assert!(r.frontmatter.applies_when.is_some(), "appliesWhen is still merged");
    let info = r.imported.as_ref().unwrap();
    use syscribe_model::overlay::FieldOrigin;
    assert_eq!(info.field_origins.get("appliesWhen"), Some(&FieldOrigin::Overlay));
    assert_eq!(info.field_origins.get("name"), Some(&FieldOrigin::Base));
    assert_eq!(info.field_origins.get("status"), Some(&FieldOrigin::Default));
    assert!(r.frontmatter.extra.get("overlays").is_none() && r.frontmatter.extra.get("baseHash").is_none());
}

#[test]
fn tc004_local_notes_are_not_part_of_the_suspect_projection() {
    let fx = Fx::new();
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\n---\n\nFirst notes.\n");
    let elems = syscribe_model::walker::walk_model(&fx.model()).unwrap();
    let r = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-IMP-001")).unwrap();
    assert_eq!(syscribe_model::overlay::local_notes(r).map(str::trim), Some("First notes."));
    assert!(r.doc.contains("boot within 2 s") && !r.doc.contains("First notes"), "base body kept apart");
    let h = syscribe_model::suspect::projection_hash(r);
    fx.write(
        "Tests/TC-IMP-001.md",
        &format!("---\ntype: TestCase\nid: TC-IMP-001\nname: Boot\nstatus: active\ntestLevel: L2\nverifies: [REQ-IMP-001]\ntraceBaselines:\n  REQ-IMP-001: {h}\n---\n\nChecks boot.\n"),
    );
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\n---\n\nCompletely different notes.\n");
    let f = fx.findings();
    assert!(codes(&f, "W090").is_empty(), "{f:?}");
}

#[test]
fn tc004_local_notes_are_part_of_the_baseline_seal() {
    let fx = Fx::new();
    fx.git_init();
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\n---\n\nFirst notes.\n");
    fx.commit("init");
    let (o, c) = fx.run(&["baseline", "create", "--tag", "REL-2026-07", "--allow-dirty"]);
    assert_eq!(c, 0, "{o}");
    let manifest = std::fs::read_to_string(fx.dir.join("baselines/BL-2026-07.manifest.json")).unwrap();
    let m: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    let entry = m["elements"].as_array().unwrap().iter().find(|e| e["id"] == "REQ-IMP-001").expect("in manifest").clone();
    assert!(entry["file"].as_str().unwrap().ends_with("Imported/REQ-IMP-001.md"), "{entry}");
    assert!(entry["overlay"].as_str().unwrap().ends_with("Overlays/Imported/REQ-IMP-001.md"), "{entry}");
    let (o, c) = fx.run(&["set", "BL-2026-07", "status=approved"]);
    assert_eq!(c, 0, "{o}");
    assert!(codes(&fx.findings(), "W520").is_empty());
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\n---\n\nEdited notes.\n");
    let f = fx.findings();
    assert_eq!(codes(&f, "W520").len(), 1, "{f:?}");
}

#[test]
fn tc004_find_searches_local_notes() {
    let fx = Fx::new();
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\n---\n\nOnly here: zebra.\n");
    let (o, _) = fx.run(&["find", "zebra"]);
    assert!(o.contains("Imported::REQ-IMP-001"), "{o}");
}

#[test]
fn tc004_the_merged_elements_file_is_the_base_file() {
    let fx = Fx::new();
    fx.baselined_overlay("reqDomain: software\n");
    let elems = syscribe_model::walker::walk_model(&fx.model()).unwrap();
    let r = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-IMP-001")).unwrap();
    assert!(r.file_path.ends_with(BASE_001_PATH), "{}", r.file_path);
    assert!(syscribe_model::overlay::overlay_path(r).is_some_and(|p| p.ends_with(OV_001)));
}

// ── TC-TRS-OVERLAY-005 ────────────────────────────────────────────────────────

#[test]
fn tc005_no_overlay_means_an_injected_draft_status() {
    let fx = Fx::new();
    let f = fx.findings();
    assert!(codes(&f, "E004").is_empty(), "{f:?}");
    let elems = syscribe_model::walker::walk_model(&fx.model()).unwrap();
    let r = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-IMP-001")).unwrap();
    assert_eq!(r.frontmatter.status.as_deref(), Some("draft"));
    assert_eq!(r.imported.as_ref().unwrap().field_origins.get("status"), Some(&syscribe_model::overlay::FieldOrigin::Default));
    let (s, _) = fx.run(&["show", "REQ-IMP-001"]);
    assert!(s.contains("draft"), "{s}");
}

#[test]
fn tc005_an_overlay_status_drives_the_gates() {
    let fx = Fx::new();
    fx.baselined_overlay("status: approved\n");
    let f = fx.findings();
    assert!(codes(&f, "W300").iter().any(|m| m.contains("REQ-IMP-001")), "{f:?}");
}

#[test]
fn tc005_source_status_is_inert() {
    let a = Fx::new();
    let b = Fx::new();
    b.write(BASE_001_PATH, &BASE_001.replacen("extRef: reqif:OEM-1\n", "extRef: reqif:OEM-1\nsourceStatus: Approved\n", 1));
    for fx in [&a, &b] {
        fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\nstatus: approved\n---\n");
    }
    assert_eq!(a.findings(), b.findings());
}

// ── TC-TRS-OVERLAY-006 ────────────────────────────────────────────────────────

#[test]
fn tc006_an_unchanged_base_is_silent() {
    let fx = Fx::new();
    fx.baselined_overlay("status: approved\n");
    assert!(codes(&fx.findings(), "W570").is_empty());
}

#[test]
fn tc006_a_change_to_the_hashed_content_raises_w570() {
    for (what, from, to) in [
        ("body", "boot within 2 s", "boot within 3 s"),
        ("name", "name: Boot time", "name: Boot duration"),
        ("extRef", "extRef: reqif:OEM-1", "extRef: reqif:OEM-9"),
    ] {
        let fx = Fx::new();
        fx.baselined_overlay("status: approved\n");
        fx.write(BASE_001_PATH, &BASE_001.replace(from, to));
        let f = fx.findings();
        let w = codes(&f, "W570");
        assert_eq!(w.len(), 1, "{what}: {f:?}");
        assert!(w[0].starts_with(OV_001), "{what}: {w:?}");
        let (_, c) = fx.run(&["validate", "--deny", "W570"]);
        assert_eq!(c, 2, "{what}");
    }
}

#[test]
fn tc006_origin_and_source_status_are_not_hashed() {
    let fx = Fx::new();
    fx.write(BASE_001_PATH, &BASE_001.replacen("extRef: reqif:OEM-1\n", "extRef: reqif:OEM-1\nsourceStatus: Draft\norigin: {importedAt: \"1\"}\n", 1));
    fx.baselined_overlay("status: approved\n");
    fx.write(BASE_001_PATH, &BASE_001.replacen("extRef: reqif:OEM-1\n", "extRef: reqif:OEM-1\nsourceStatus: Approved\norigin: {importedAt: \"2\"}\n", 1));
    assert!(codes(&fx.findings(), "W570").is_empty());
}

#[test]
fn tc006_w570_is_draft_suppressed() {
    let fx = Fx::new();
    fx.baselined_overlay("status: draft\n");
    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    assert!(codes(&fx.findings(), "W570").is_empty());
    // with no status at all the injected draft suppresses it too
    let fx = Fx::new();
    fx.baselined_overlay("reqDomain: software\n");
    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    assert!(codes(&fx.findings(), "W570").is_empty());
}

#[test]
fn tc006_an_overlay_with_no_base_hash_is_unbaselined() {
    let fx = Fx::new();
    fx.write("Overlays/Imported/Sub/REQ-IMP-002.md", "---\ntype: Overlay\noverlays: REQ-IMP-002\nstatus: approved\n---\n");
    fx.write("Imported/Sub/REQ-IMP-002.md", &BASE_002.replace("telltales", "warning lamps"));
    assert!(codes(&fx.findings(), "W570").is_empty());
}

// ── TC-TRS-OVERLAY-007 ────────────────────────────────────────────────────────

#[test]
fn tc007_a_local_field_finding_goes_to_the_overlay() {
    let fx = Fx::new();
    fx.baselined_overlay("status: approved\n");
    let f = fx.findings();
    assert!(has(&f, "W300", OV_001), "{f:?}");
    assert!(!has(&f, "W300", BASE_001_PATH), "{f:?}");
}

#[test]
fn tc007_a_source_content_finding_stays_on_the_base_with_a_hint() {
    let fx = Fx::with_label("dng");
    fx.write("Imported/REQ-IMP-003.md", "---\ntype: Requirement\nid: REQ-IMP-003\nname: Empty\n---\n");
    fx.write("Overlays/Imported/REQ-IMP-003.md", "---\ntype: Overlay\noverlays: REQ-IMP-003\nstatus: approved\n---\n");
    let f = fx.findings();
    let e: Vec<_> = codes(&f, "E012");
    assert_eq!(e.len(), 1, "{f:?}");
    assert!(e[0].starts_with("Imported/REQ-IMP-003.md"), "{e:?}");
    assert!(e[0].contains("fix in dng and re-import"), "{e:?}");
}

fn amendments_fixture() -> Fx {
    let fx = Fx::new();
    fx.write(".syscribe.toml", "[traceability]\nrequire_amendments = true\n");
    fx.git_init();
    fx.baselined_overlay("status: approved\n");
    fx.commit("approve REQ-IMP-001 locally");
    fx
}

#[test]
fn tc007_w324_ignores_source_text_changes_and_w570_reports_them() {
    let fx = amendments_fixture();
    assert!(codes(&fx.findings(), "W324").is_empty());
    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    fx.commit("re-import");
    let f = fx.findings();
    assert_eq!(codes(&f, "W570").len(), 1, "{f:?}");
    assert!(codes(&f, "W324").is_empty(), "{f:?}");
}

#[test]
fn tc007_w324_applies_to_overlay_changes() {
    let fx = amendments_fixture();
    let ov = fx.read(OV_001);
    fx.write(OV_001, &ov.replace("status: approved\n", "status: approved\nappliesWhen: FEAT-A\n"));
    fx.commit("gate REQ-IMP-001");
    let f = fx.findings();
    let w = codes(&f, "W324");
    assert_eq!(w.len(), 1, "{f:?}");
    assert!(w[0].starts_with(OV_001), "{w:?}");
    // recording an amendment (by hand here; `set … amendment.add` writes to the overlay in a
    // later phase) clears it
    let today = syscribe_model::residual_risk::today();
    let ov = fx.read(OV_001);
    fx.write(
        OV_001,
        &ov.replace("appliesWhen: FEAT-A\n", &format!("appliesWhen: FEAT-A\namendments:\n  - {{date: \"{today}\", by: alice, reason: r, kind: clarification}}\n")),
    );
    let f = fx.findings();
    assert!(codes(&f, "W324").is_empty(), "{f:?}");
}

// ── Phase 2: write paths (TC-TRS-OVERLAY-001 refusal, -006, -008) ────────────

impl Fx {
    /// Every file of the model, relative path → bytes.
    fn snapshot(&self) -> std::collections::BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    out.insert(p.strip_prefix(root).unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap());
                }
            }
        }
        let mut out = std::collections::BTreeMap::new();
        walk(&self.model(), &self.model(), &mut out);
        out
    }

    /// The files that differ between two snapshots.
    fn changed(&self, before: &std::collections::BTreeMap<String, Vec<u8>>) -> Vec<String> {
        let after = self.snapshot();
        let keys: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        keys.into_iter().filter(|k| before.get(*k) != after.get(*k)).cloned().collect()
    }

    /// `show <key>`'s contentHash.
    fn content_hash(&self, key: &str) -> String {
        let (out, c) = self.run(&["show", key]);
        assert_eq!(c, 0, "{out}");
        out.lines()
            .find_map(|l| l.strip_prefix("| **contentHash** | ").map(|r| r.trim_end_matches(" |").trim().to_string()))
            .unwrap_or_else(|| panic!("no contentHash in: {out}"))
    }
}

/// The imported fixture plus a feature `FEAT-FA` (the TC's `FEAT-A` is not a valid appliesWhen operand: a one-character id segment), a native stakeholder requirement and an accepted ADR.
fn writes_fixture() -> Fx {
    let fx = Fx::new();
    fx.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n");
    fx.write("Features/FeatA.md", "---\ntype: FeatureDef\nid: FEAT-FA\nname: FeatA\n---\n\nFeature A.\n");
    with_stakeholder_and_adr(&fx);
    fx
}

#[test]
fn tc001_writes_to_imported_elements_are_refused_naming_the_label() {
    let fx = Fx::new();
    let before = fx.snapshot();
    for args in [&["set", "REQ-IMP-001", "name=x"][..], &["set", "REQ-IMP-002", "name=x"], &["move", "Imported::Sub", "Other"]] {
        let (o, c) = fx.run(args);
        assert_eq!(c, 1, "{args:?}: {o}");
        assert!(o.contains("reqif"), "{args:?} names the label: {o}");
    }
    assert!(fx.changed(&before).is_empty(), "{:?}", fx.changed(&before));
}

#[test]
fn tc006_writing_a_local_field_does_not_refresh_base_hash() {
    let fx = Fx::new();
    fx.baselined_overlay("status: approved\n");
    let hash_line = |t: &str| t.lines().find(|l| l.starts_with("baseHash:")).unwrap().to_string();
    let stored = hash_line(&fx.read(OV_001));
    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    assert_eq!(codes(&fx.findings(), "W570").len(), 1);
    let (o, c) = fx.run(&["set", "REQ-IMP-001", "tags.add", "x"]);
    assert_eq!(c, 0, "{o}");
    let ov = fx.read(OV_001);
    assert!(ov.contains("tags:") && ov.contains("- x"), "{ov}");
    assert_eq!(hash_line(&ov), stored, "baseHash is byte-identical");
    assert_eq!(codes(&fx.findings(), "W570").len(), 1, "W570 is still raised");
}

#[test]
fn tc008_applies_when_creates_the_overlay() {
    let fx = writes_fixture();
    let base = fx.read(BASE_001_PATH);
    let before = fx.snapshot();
    let (o, c) = fx.run(&["applies-when", "REQ-IMP-001", "--set", "FEAT-FA"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains(OV_001), "names the overlay file it wrote: {o}");
    assert_eq!(fx.changed(&before), vec![OV_001.to_string()]);
    let ov = fx.read(OV_001);
    assert!(ov.starts_with("---\ntype: Overlay\noverlays: REQ-IMP-001\n"), "{ov}");
    assert!(ov.contains(&format!("baseHash: {}", fx.base_hash("REQ-IMP-001"))), "{ov}");
    assert!(ov.contains("appliesWhen: FEAT-FA"), "{ov}");
    assert_eq!(fx.read(BASE_001_PATH), base, "the base file is byte-identical");
    let f = fx.findings();
    assert!(overlay_codes(&f).is_empty(), "{f:?}");
}

#[test]
fn tc008_a_package_overlay_is_created_as_the_mirrored_index() {
    let fx = Fx::new();
    let before = fx.snapshot();
    let (o, c) = fx.run(&["set", "Imported", "tags.add", "oem"]);
    assert_eq!(c, 0, "{o}");
    let ov = "Overlays/Imported/_index.md";
    assert_eq!(fx.changed(&before), vec![ov.to_string()]);
    let text = fx.read(ov);
    assert!(text.contains("overlays: Imported") && text.contains("baseHash: blake3:") && text.contains("- oem"), "{text}");
    assert!(overlay_codes(&fx.findings()).is_empty());
}

#[test]
fn tc008_other_local_writes_go_to_the_overlay() {
    let cases: &[&[&str]] = &[
        &["set", "REQ-IMP-001", "status=review"],
        &["set", "REQ-IMP-001", "tags.add", "x"],
        &["set", "REQ-IMP-001", "derivedFrom.add", "REQ-STK-001"],
        &["set", "REQ-IMP-001", "amendment.add", "kind=clarification", "reason=r", "--by", "alice"],
        &["applies-when", "REQ-IMP-001", "--clear"],
    ];
    for args in cases {
        let fx = writes_fixture();
        fx.baselined_overlay("breakdownAdr: ADR-X-001\nappliesWhen: FEAT-FA\n");
        let before = fx.snapshot();
        let (o, c) = fx.run(args);
        assert_eq!(c, 0, "{args:?}: {o}");
        assert_eq!(fx.changed(&before), vec![OV_001.to_string()], "{args:?}: {o}");
        assert!(o.contains(OV_001), "{args:?} names the overlay: {o}");
    }
}

#[test]
fn tc008_suspect_accept_writes_trace_baselines_to_the_overlay() {
    let fx = writes_fixture();
    let stale = format!("blake3:{}", "0".repeat(64));
    fx.baselined_overlay(&format!("status: approved\nderivedFrom: [REQ-STK-001]\nbreakdownAdr: ADR-X-001\ntraceBaselines:\n  REQ-STK-001: \"{stale}\"\n"));
    assert!(codes(&fx.findings(), "W090").iter().any(|m| m.starts_with(OV_001)), "{:?}", fx.findings());
    let before = fx.snapshot();
    let (o, c) = fx.run(&["suspect", "accept", "REQ-IMP-001", "REQ-STK-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains(OV_001), "names the overlay: {o}");
    assert_eq!(fx.changed(&before), vec![OV_001.to_string()]);
    assert!(!fx.read(OV_001).contains(&stale));
    assert!(codes(&fx.findings(), "W090").is_empty());
}

#[test]
fn tc008_writes_to_source_owned_content_are_refused() {
    let fx = writes_fixture();
    let before = fx.snapshot();
    for args in [&["set", "REQ-IMP-001", "name=New"][..], &["move", "REQ-IMP-001", "Other::REQ-IMP-001"]] {
        let (o, c) = fx.run(args);
        assert_eq!(c, 1, "{args:?}: {o}");
        assert!(o.contains("reqif"), "{args:?}: {o}");
    }
    let (o, c) = fx.run(&["set", "REQ-IMP-001", "name=New"]);
    assert!(c == 1 && o.contains("change it in reqif and re-import"), "{o}");
    // a native element may not be moved into an imported package either
    let (o, c) = fx.run(&["move", "Native::REQ-STK-001", "Imported::REQ-STK-001"]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("reqif"), "{o}");
    assert!(fx.changed(&before).is_empty(), "{:?}", fx.changed(&before));
}

#[test]
fn tc008_the_fsio_guard_is_the_backstop() {
    use syscribe_model::fsio;
    let fx = writes_fixture();
    let root = fx.model();
    let elems = syscribe_model::walker::walk_model(&root).unwrap();
    syscribe_model::overlay::install_guard(&root, &elems);
    let before = fx.snapshot();
    let base = fx.path(BASE_001_PATH);
    let denied = |r: std::io::Result<()>, what: &str| {
        let e = r.expect_err(what);
        assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied, "{what}: {e}");
        assert!(e.to_string().contains("reqif"), "{what}: {e}");
    };
    denied(fsio::write(&base, "x"), "write a base file");
    denied(fsio::write_atomic(&base, "x"), "atomic write of a base file");
    denied(fsio::remove_file(&base), "delete a base file");
    denied(fsio::rename(&base, fx.path("Native/REQ-IMP-001.md")), "rename a base file");
    denied(fsio::write(fx.path("Imported/REQ-IMP-009.md"), "x"), "create a file under Imported/");
    denied(fsio::create_dir_all(fx.path("Imported/New")), "create a directory under Imported/");
    // the guarded-write engine (MCP, web) sees every file a commit would change
    let cfg = syscribe_model::config::ValidateConfig::with_model_root(&root);
    let out = syscribe_model::mutate::guarded_write(&root, &elems, &cfg, false, false, false, |r: &Path| {
        std::fs::write(r.join(BASE_001_PATH), "x").map_err(|e| e.to_string())
    });
    assert!(!out.written && out.reason.as_deref().is_some_and(|r| r.contains("read-only")), "{:?}", out.reason);
    assert!(fx.changed(&before).is_empty(), "{:?}", fx.changed(&before));
    // a native file and a new overlay are fine
    fsio::create_dir_all(fx.path("Overlays/Imported")).unwrap();
    fsio::write(fx.path("Overlays/Imported/REQ-IMP-001.md"), "---\ntype: Overlay\noverlays: REQ-IMP-001\n---\n").unwrap();
    // only the importer may write a base file
    {
        let _token = fsio::importer_exemption();
        fsio::write(&base, BASE_001).unwrap();
    }
    denied(fsio::write(&base, BASE_001), "the exemption ends with its token");
    syscribe_model::overlay::install_guard(&root, &[]);
    fsio::write(&base, BASE_001).unwrap();
}

#[test]
fn tc008_move_rewrites_references_in_overlays_not_in_bases() {
    let fx = writes_fixture();
    let base = BASE_001.replace("within 2 s.", "within 2 s (see Native::REQ-STK-001).");
    fx.write(BASE_001_PATH, &base);
    fx.baselined_overlay("derivedFrom: [Native::REQ-STK-001]\nbreakdownAdr: ADR-X-001\n");
    let (o, c) = fx.run(&["move", "Native::REQ-STK-001", "Stakeholder::REQ-STK-001"]);
    assert_eq!(c, 0, "{o}");
    let ov = fx.read(OV_001);
    assert!(ov.contains("derivedFrom: [Stakeholder::REQ-STK-001]"), "{ov}");
    assert_eq!(fx.read(BASE_001_PATH), base, "the base file is byte-identical");
    assert!(fx.path("Stakeholder/REQ-STK-001.md").exists());
}

#[test]
fn tc008_dry_run_commit_and_expect_hash_apply_to_the_overlay() {
    let fx = writes_fixture();
    fx.git_init();
    fx.baselined_overlay("breakdownAdr: ADR-X-001\n");
    fx.commit("fixture");
    let before = fx.snapshot();
    let (o, c) = fx.run(&["set", "REQ-IMP-001", "status=review", "--dry-run"]);
    assert_eq!(c, 0, "{o}");
    assert!(fx.changed(&before).is_empty(), "{o}");

    let stale = fx.content_hash("REQ-IMP-001");
    let (o, c) = fx.run(&["set", "REQ-IMP-001", "status=review", "--by", "alice", "--reason", "r", "--commit"]);
    assert_eq!(c, 0, "{o}");
    let show = Command::new("git").arg("-C").arg(&fx.dir).args(["show", "--name-only", "--format=", "HEAD"]).output().unwrap();
    let files: Vec<String> = String::from_utf8_lossy(&show.stdout).lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
    assert_eq!(files, vec![format!("model/{OV_001}")], "exactly the overlay is committed");

    let (o, c) = fx.run(&["set", "REQ-IMP-001", "status=approved", "--expect-hash", &stale]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("changed since it was read"), "{o}");
    let current = fx.content_hash("REQ-IMP-001");
    assert_ne!(current, stale, "the merged contentHash covers the overlay");
    let (o, c) = fx.run(&["set", "REQ-IMP-001", "tags.add", "y", "--expect-hash", &current]);
    assert_eq!(c, 0, "{o}");
}

// ── Phase 3: overlay list|accept|show (TC-TRS-OVERLAY-006) ──────────────────

const OV_002: &str = "Overlays/Imported/Sub/REQ-IMP-002.md";
const OV_PKG: &str = "Overlays/Imported/_index.md";

impl Fx {
    /// Write an overlay of `target` at `rel` with a current `baseHash` and `fields`.
    fn baselined(&self, rel: &str, target: &str, hash_of: &str, fields: &str) {
        let h = self.hash_of(hash_of);
        self.write(rel, &format!("---\ntype: Overlay\noverlays: {target}\nbaseHash: {h}\n{fields}---\n"));
    }

    /// The current `baseHash` of the imported element whose id or qualified name is `key`.
    fn hash_of(&self, key: &str) -> String {
        let elems = syscribe_model::walker::walk_model(&self.model()).unwrap();
        let e = elems
            .iter()
            .find(|e| e.frontmatter.id.as_deref() == Some(key) || e.qualified_name == key)
            .unwrap_or_else(|| panic!("no element {key}"));
        e.imported.as_ref().expect("imported").base_hash.clone()
    }

    /// `overlay list --json` as `(target, path relative to the model root, state)`.
    fn overlay_list(&self) -> Vec<(String, String, String)> {
        let (out, c) = self.run(&["overlay", "list", "--json"]);
        assert_eq!(c, 0, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
        let root = self.model().display().to_string();
        v["overlays"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| {
                let p = o["path"].as_str().unwrap();
                let rel = p.strip_prefix(&root).map(|r| r.trim_start_matches('/')).unwrap_or(p);
                (o["target"].as_str().unwrap_or("").to_string(), rel.to_string(), o["state"].as_str().unwrap().to_string())
            })
            .collect()
    }

    fn state_of(&self, path: &str) -> String {
        self.overlay_list().into_iter().find(|(_, p, _)| p == path).map(|(_, _, s)| s).unwrap_or_else(|| panic!("{path} not listed"))
    }
}

#[test]
fn tc006_overlay_list_reports_every_state() {
    let fx = Fx::new();
    fx.write("Imported/REQ-IMP-003.md", "---\ntype: Requirement\nid: REQ-IMP-003\nname: Three\n---\n\nThe system shall be third.\n");
    fx.write("Native/REQ-NAT-001.md", "---\ntype: Requirement\nid: REQ-NAT-001\nname: Native\nstatus: draft\n---\n\nThe system shall be native.\n");
    fx.baselined_overlay("status: approved\n"); // current
    fx.baselined(OV_002, "REQ-IMP-002", "REQ-IMP-002", "status: approved\n");
    fx.write("Imported/Sub/REQ-IMP-002.md", &BASE_002.replace("telltales", "warning lamps")); // → stale
    fx.write(OV_PKG, "---\ntype: Overlay\noverlays: Imported\ntags: [oem]\n---\n"); // unbaselined
    fx.write("Overlays/Gone.md", "---\ntype: Overlay\noverlays: REQ-IMP-999\n---\n"); // dangling
    fx.write("Overlays/Native.md", "---\ntype: Overlay\noverlays: REQ-NAT-001\n---\n"); // invalid
    fx.write("Overlays/Dup1.md", "---\ntype: Overlay\noverlays: REQ-IMP-003\n---\n"); // duplicate
    fx.write("Overlays/Dup2.md", "---\ntype: Overlay\noverlays: REQ-IMP-003\n---\n"); // duplicate
    let got = fx.overlay_list();
    let want = vec![
        ("REQ-IMP-003", "Overlays/Dup1.md", "duplicate"),
        ("REQ-IMP-003", "Overlays/Dup2.md", "duplicate"),
        ("REQ-IMP-999", "Overlays/Gone.md", "dangling"),
        ("REQ-IMP-001", OV_001, "current"),
        ("REQ-IMP-002", OV_002, "stale"),
        ("Imported", OV_PKG, "unbaselined"),
        ("REQ-NAT-001", "Overlays/Native.md", "invalid"),
    ];
    let want: Vec<(String, String, String)> = want.into_iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect();
    assert_eq!(got, want);
    // the text form names the same states and paths
    let (out, c) = fx.run(&["overlay", "list"]);
    assert_eq!(c, 0, "{out}");
    assert!(out.starts_with("# Overlays (7)"), "{out}");
    for (target, path, state) in &want {
        assert!(out.lines().any(|l| l.contains(state.as_str()) && l.contains(target.as_str()) && l.ends_with(path.as_str())), "{state} {target} {path}: {out}");
    }
    // a model without overlays lists none
    let (out, c) = Fx::new().run(&["overlay", "list"]);
    assert_eq!(c, 0);
    assert!(out.contains("# Overlays (0)") && out.contains("(none)"), "{out}");
}

#[test]
fn tc006_an_unchanged_base_lists_current_and_a_changed_one_stale() {
    let fx = Fx::new();
    fx.baselined_overlay("status: approved\n");
    assert_eq!(fx.state_of(OV_001), "current");
    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    assert_eq!(fx.state_of(OV_001), "stale");
    // stale is a hash comparison: a draft overlay is listed stale although W570 is suppressed
    let fx = Fx::new();
    fx.baselined_overlay("status: draft\n");
    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    assert!(codes(&fx.findings(), "W570").is_empty());
    assert_eq!(fx.state_of(OV_001), "stale");
}

#[test]
fn tc006_overlay_accept_clears_w570_and_dry_run_writes_nothing() {
    let fx = Fx::new();
    fx.baselined_overlay("status: approved\n");
    let before_text = fx.read(OV_001);
    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    assert_eq!(codes(&fx.findings(), "W570").len(), 1);

    let before = fx.snapshot();
    let (o, c) = fx.run(&["overlay", "accept", "REQ-IMP-001", "--dry-run"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("would accept REQ-IMP-001"), "{o}");
    assert!(fx.changed(&before).is_empty(), "--dry-run writes nothing: {:?}", fx.changed(&before));

    let (o, c) = fx.run(&["overlay", "accept", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("accepted REQ-IMP-001") && o.contains(OV_001), "names the overlay: {o}");
    assert_eq!(fx.changed(&before), vec![OV_001.to_string()]);
    let after = fx.read(OV_001);
    let new_hash = fx.base_hash("REQ-IMP-001");
    assert!(after.contains(&format!("baseHash: {new_hash}\n")), "{after}");
    // a minimal edit: only the baseHash line differs
    let diff: Vec<(&str, &str)> = before_text.lines().zip(after.lines()).filter(|(a, b)| a != b).collect();
    assert_eq!(diff.len(), 1, "{diff:?}");
    assert!(diff[0].0.starts_with("baseHash:"), "{diff:?}");
    assert_eq!(before_text.lines().count(), after.lines().count());
    assert!(codes(&fx.findings(), "W570").is_empty());
    assert_eq!(fx.state_of(OV_001), "current");

    // accepting a current overlay changes nothing
    let before = fx.snapshot();
    let (o, c) = fx.run(&["overlay", "accept", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("already current"), "{o}");
    assert!(fx.changed(&before).is_empty());
}

#[test]
fn tc006_overlay_accept_all_and_package_overlays() {
    let fx = Fx::new();
    fx.baselined(OV_002, "REQ-IMP-002", "REQ-IMP-002", "status: approved\n");
    fx.baselined(OV_PKG, "Imported", "Imported", "tags: [oem]\n");
    fx.write("Imported/Sub/REQ-IMP-002.md", &BASE_002.replace("telltales", "warning lamps"));
    let pkg = fx.read("Imported/_index.md");
    fx.write("Imported/_index.md", &pkg.replace("OEM specification", "OEM specification, revision B"));
    // an unbaselined overlay is accepted too: baseHash is inserted after `overlays:`
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\nstatus: review\n---\n");
    let w = codes(&fx.findings(), "W570");
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w.iter().any(|m| m.starts_with(OV_002)) && w.iter().any(|m| m.starts_with(OV_PKG)), "{w:?}");

    let before = fx.snapshot();
    let (o, c) = fx.run(&["overlay", "accept", "--all", "--dry-run"]);
    assert_eq!(c, 0, "{o}");
    assert!(fx.changed(&before).is_empty(), "{o}");

    let (o, c) = fx.run(&["overlay", "accept", "--all"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(fx.changed(&before), vec![OV_001.to_string(), OV_002.to_string(), OV_PKG.to_string()], "{o}");
    assert!(codes(&fx.findings(), "W570").is_empty());
    assert!(fx.overlay_list().iter().all(|(_, _, s)| s == "current"), "{:?}", fx.overlay_list());
    assert_eq!(
        fx.read(OV_001),
        format!("---\ntype: Overlay\noverlays: REQ-IMP-001\nbaseHash: {}\nstatus: review\n---\n", fx.base_hash("REQ-IMP-001"))
    );
    let (o, c) = fx.run(&["overlay", "accept", "--all"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("No stale or unbaselined overlay"), "{o}");

    // `overlay accept Imported` names a package by its qualified name
    fx.write("Imported/_index.md", &pkg.replace("OEM specification", "OEM specification, revision C"));
    assert_eq!(fx.state_of(OV_PKG), "stale");
    let (o, c) = fx.run(&["overlay", "accept", "Imported"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(fx.state_of(OV_PKG), "current");
}

#[test]
fn tc006_overlay_accept_and_show_refuse_what_has_no_overlay() {
    let fx = Fx::new();
    with_stakeholder_and_adr(&fx);
    let before = fx.snapshot();
    for args in [
        &["overlay", "accept", "REQ-STK-001"][..],
        &["overlay", "accept", "REQ-IMP-001"],
        &["overlay", "accept", "REQ-NOPE-001"],
        &["overlay", "accept"],
        &["overlay", "accept", "REQ-IMP-001", "--all"],
        &["overlay", "show", "REQ-STK-001"],
        &["overlay", "show", "REQ-IMP-001"],
        &["overlay", "show"],
        &["overlay", "bogus"],
        &["overlay"],
    ] {
        let (o, c) = fx.run(args);
        assert_eq!(c, 1, "{args:?}: {o}");
    }
    let (o, _) = fx.run(&["overlay", "accept", "REQ-STK-001"]);
    assert!(o.contains("not imported"), "{o}");
    let (o, _) = fx.run(&["overlay", "accept", "REQ-IMP-001"]);
    assert!(o.contains("no overlay"), "{o}");
    let (o, c) = fx.run(&["overlay", "list", "--bogus"]);
    assert_eq!(c, 1, "unknown option: {o}");
    assert!(fx.changed(&before).is_empty(), "{:?}", fx.changed(&before));
}

#[test]
fn tc006_overlay_show_prints_fields_and_a_git_diff_of_the_base() {
    let fx = Fx::new();
    fx.git_init();
    fx.baselined_overlay("status: approved\nreqDomain: software\n");
    let ov = fx.read(OV_001);
    fx.write(OV_001, &format!("{ov}\nCold boot only.\n"));
    fx.commit("overlay REQ-IMP-001");
    // unchanged: no diff to review
    let (o, c) = fx.run(&["overlay", "show", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("| **state** | current |") && o.contains("The base matches baseHash"), "{o}");

    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    fx.commit("re-import");
    let (o, c) = fx.run(&["overlay", "show", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("# Overlay of REQ-IMP-001"), "{o}");
    assert!(o.contains("| **target** | REQ-IMP-001 (Imported::REQ-IMP-001) |"), "{o}");
    assert!(o.contains("| **importedFrom** | reqif |"), "{o}");
    assert!(o.contains(OV_001) && o.contains(BASE_001_PATH), "{o}");
    assert!(o.contains("| **state** | stale |"), "{o}");
    assert!(o.contains("| status | approved |") && o.contains("| reqDomain | software |"), "the overlay's fields: {o}");
    assert!(o.contains("## Local notes") && o.contains("Cold boot only."), "{o}");
    assert!(o.contains("```diff"), "{o}");
    assert!(o.contains("-The system shall boot within 2 s.") && o.contains("+The system shall boot within 3 s."), "{o}");
    assert!(!o.contains("No diff is available"), "{o}");

    // accept with provenance commits exactly the overlay
    let (o, c) = fx.run(&["overlay", "accept", "REQ-IMP-001", "--by", "alice", "--reason", "re-reviewed", "--commit"]);
    assert_eq!(c, 0, "{o}");
    let git_out = |args: &[&str]| String::from_utf8_lossy(&Command::new("git").arg("-C").arg(&fx.dir).args(args).output().unwrap().stdout).into_owned();
    let head = git_out(&["show", "-s", "--format=%an%n%B", "HEAD"]);
    assert!(head.starts_with("alice\n") && head.contains("Syscribe-Reason: re-reviewed"), "{head}");
    let files: Vec<String> = git_out(&["show", "--name-only", "--format=", "HEAD"]).lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
    assert_eq!(files, vec![format!("model/{OV_001}")], "exactly the overlay is committed");
}

#[test]
fn tc006_overlay_show_without_git_says_no_diff_is_available() {
    let fx = Fx::new();
    fx.baselined_overlay("status: approved\n");
    fx.write(BASE_001_PATH, &BASE_001.replace("2 s", "3 s"));
    let (o, c) = fx.run(&["overlay", "show", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("| status | approved |"), "{o}");
    assert!(o.contains("No diff is available") && o.contains("git"), "{o}");
    // with git but no commit whose base matched baseHash
    let fx = Fx::new();
    fx.git_init();
    fx.write(OV_001, &format!("---\ntype: Overlay\noverlays: REQ-IMP-001\nbaseHash: blake3:{}\nstatus: approved\n---\n", "0".repeat(64)));
    fx.commit("fixture");
    let (o, c) = fx.run(&["overlay", "show", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("No diff is available") && o.contains("no commit"), "{o}");
    // an unbaselined overlay has nothing to compare with
    let fx = Fx::new();
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\n---\n");
    let (o, c) = fx.run(&["overlay", "show", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("| **state** | unbaselined |") && o.contains("_(no local fields)_") && o.contains("No diff is available"), "{o}");
}

// ── Phase 3: provenance display (TC-TRS-OVERLAY-010, -004, -005) ─────────────

/// The imported fixture with an `origin:` block on REQ-IMP-001 and an overlay with a status and a body.
fn display_fixture() -> Fx {
    let fx = Fx::new();
    fx.write(BASE_001_PATH, &BASE_001.replacen("extRef: reqif:OEM-1\n", "extRef: reqif:OEM-1\norigin: {document: spec.reqif, importedAt: \"2026-11-30\"}\n", 1));
    fx.baselined_overlay("status: approved\nreqDomain: software\n");
    let ov = fx.read(OV_001);
    fx.write(OV_001, &format!("{ov}\nWe read *boot* as a cold boot.\n"));
    fx
}

fn row<'a>(out: &'a str, field: &str) -> &'a str {
    let prefix = format!("| **{field}** | ");
    out.lines().find_map(|l| l.strip_prefix(prefix.as_str())).map(|r| r.trim_end_matches(" |")).unwrap_or_else(|| panic!("no {field} row in: {out}"))
}

#[test]
fn tc010_show_marks_import_field_origin_and_local_notes() {
    let fx = display_fixture();
    let (o, c) = fx.run(&["show", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(row(&o, "importedFrom"), "reqif (document: spec.reqif, importedAt: 2026-11-30)");
    assert!(row(&o, "overlay").starts_with(&fx.path(OV_001).display().to_string()), "{o}");
    assert!(row(&o, "overlay").ends_with("(current)"), "{o}");
    let origins = row(&o, "fieldOrigin");
    assert!(origins.contains("name: base") && origins.contains("extRef: base") && origins.contains("status: overlay") && origins.contains("reqDomain: overlay"), "{origins}");
    assert_eq!(row(&o, "status"), "approved (overlay)");
    assert_eq!(row(&o, "file"), fx.path(BASE_001_PATH).display().to_string(), "the file stays the base");
    let doc = o.find("## Documentation").expect("doc section");
    let notes = o.find("## Local notes").expect("local notes section");
    assert!(doc < notes, "local notes come after the source text: {o}");
    assert!(o[doc..notes].contains("The system shall boot within 2 s."), "{o}");
    assert!(o[notes..].contains("We read *boot* as a cold boot."), "{o}");
    // show gains no option
    let (o, c) = fx.run(&["show", "REQ-IMP-001", "--provenance"]);
    assert_eq!(c, 1, "{o}");
}

#[test]
fn tc010_show_marks_a_stale_overlay() {
    let fx = display_fixture();
    fx.write(BASE_001_PATH, &fx.read(BASE_001_PATH).replace("2 s", "3 s"));
    let (o, c) = fx.run(&["show", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    let ov = row(&o, "overlay");
    assert!(ov.contains("stale") && ov.contains("syscribe overlay accept REQ-IMP-001"), "{ov}");
}

#[test]
fn tc005_show_and_mcp_report_the_injected_draft_as_a_default() {
    let fx = Fx::new();
    let (o, c) = fx.run(&["show", "REQ-IMP-001"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(row(&o, "status"), "draft (default)");
    assert_eq!(row(&o, "overlay"), "(none)");
    assert!(row(&o, "fieldOrigin").contains("status: default"), "{o}");
    let mut mcp = common::Mcp::start(&fx.model());
    mcp.initialize();
    let r = mcp.call_tool("get_element", serde_json::json!({"ref": "REQ-IMP-001"}));
    assert_eq!(r["status"], "draft", "{r}");
    assert_eq!(r["fieldOrigins"]["status"], "default", "{r}");
    assert_eq!(r["overlay"], serde_json::Value::Null, "{r}");
}

#[test]
fn tc010_mcp_get_element_gains_imported_overlay_and_field_origins() {
    let fx = display_fixture();
    let mut mcp = common::Mcp::start(&fx.model());
    mcp.initialize();
    for args in [serde_json::json!({"ref": "REQ-IMP-001"}), serde_json::json!({"ref": "REQ-IMP-001", "detail": true})] {
        let r = mcp.call_tool("get_element", args);
        assert_eq!(r["imported"], serde_json::json!({"label": "reqif", "origin": {"document": "spec.reqif", "importedAt": "2026-11-30"}}), "{r}");
        // TC-TRS-OVERLAY-004: the element's file is the base; the overlay path is reported separately
        assert_eq!(r["file"], fx.path(BASE_001_PATH).display().to_string(), "{r}");
        assert_eq!(r["overlay"]["path"], fx.path(OV_001).display().to_string(), "{r}");
        assert_eq!(r["overlay"]["baseHash"], fx.base_hash("REQ-IMP-001"), "{r}");
        assert_eq!(r["overlay"]["state"], "current", "{r}");
        assert_eq!(r["fieldOrigins"]["name"], "base", "{r}");
        assert_eq!(r["fieldOrigins"]["status"], "overlay", "{r}");
    }
    // the read-only overlay_list tool mirrors `overlay list --json`
    let listed = mcp.call_tool("overlay_list", serde_json::json!({}));
    let (cli, c) = fx.run(&["overlay", "list", "--json"]);
    assert_eq!(c, 0, "{cli}");
    assert_eq!(listed, serde_json::from_str::<serde_json::Value>(&cli).unwrap());
    assert_eq!(listed["overlays"][0]["state"], "current", "{listed}");
    // stale shows in MCP too
    fx.write(BASE_001_PATH, &fx.read(BASE_001_PATH).replace("2 s", "3 s"));
    drop(mcp);
    let mut mcp = common::Mcp::start(&fx.model());
    mcp.initialize();
    let r = mcp.call_tool("get_element", serde_json::json!({"ref": "REQ-IMP-001"}));
    assert_eq!(r["overlay"]["state"], "stale", "{r}");
}

/// The fixture the native golden output was recorded from (with the HEAD build, before phase 3).
fn golden_fixture() -> Fx {
    let fx = Fx::new();
    fx.write(OV_001, "---\ntype: Overlay\noverlays: REQ-IMP-001\nstatus: review\n---\n\nLocal note.\n");
    fx.write("Native/_index.md", "---\ntype: Package\nname: Native\n---\n");
    fx.write(
        "Native/REQ-NAT-001.md",
        "---\ntype: Requirement\nid: REQ-NAT-001\nname: Native requirement\nstatus: approved\nreqDomain: software\ntags: [native]\n---\n\nThe system shall stay native.\n",
    );
    fx
}

fn golden(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/overlay").join(name)).unwrap()
}

#[test]
fn tc010_native_show_and_mcp_output_match_the_golden_output() {
    let fx = golden_fixture();
    let norm = |s: &str| s.replace(&fx.model().display().to_string(), "<MODEL>");
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(fx.model()).args(["show", "REQ-NAT-001"]).output().unwrap();
    assert_eq!(norm(&String::from_utf8_lossy(&o.stdout)), golden("native_show.golden"));
    let mut mcp = common::Mcp::start(&fx.model());
    mcp.initialize();
    let d = mcp.call_tool("get_element", serde_json::json!({"ref": "REQ-NAT-001", "detail": true}));
    let s = mcp.call_tool("get_element", serde_json::json!({"ref": "REQ-NAT-001"}));
    assert_eq!(norm(&serde_json::to_string_pretty(&d).unwrap()), golden("native_get_element_detail.golden.json"));
    assert_eq!(norm(&serde_json::to_string_pretty(&s).unwrap()), golden("native_get_element.golden.json"));
}

#[test]
fn tc010_export_html_shows_the_label_overlay_path_and_local_notes() {
    let fx = display_fixture();
    with_stakeholder_and_adr(&fx);
    let out = fx.dir.join("site");
    let (o, c) = fx.run(&["export-html", "--out", &out.display().to_string()]);
    assert_eq!(c, 0, "{o}");
    let page = std::fs::read_to_string(out.join("elements/Imported__REQ-IMP-001.html")).unwrap();
    assert!(page.contains("imported from <b>reqif</b>"), "{page}");
    assert!(page.contains("<code>spec.reqif</code>"), "{page}");
    assert!(page.contains(&format!("overlay <code>{OV_001}</code>")), "{page}");
    assert!(page.contains("<h2>Local notes</h2>") && page.contains("as a cold boot"), "{page}");
    assert!(page.find("boot within 2 s").unwrap() < page.find("<h2>Local notes</h2>").unwrap(), "{page}");
    assert!(page.contains("status approved <span class=\"origin\">(overlay)</span>"), "{page}");
    assert!(page.contains("(base)"), "per-field origin in the frontmatter table: {page}");
    // stale is marked
    fx.write(BASE_001_PATH, &fx.read(BASE_001_PATH).replace("2 s", "3 s"));
    let (o, c) = fx.run(&["export-html", "--out", &out.display().to_string()]);
    assert_eq!(c, 0, "{o}");
    let page = std::fs::read_to_string(out.join("elements/Imported__REQ-IMP-001.html")).unwrap();
    assert!(page.contains("<span class=\"overlay-stale\">stale</span>"), "{page}");
    // a native element's page carries none of it
    let native = std::fs::read_to_string(out.join("elements/Native__REQ-STK-001.html")).unwrap();
    for marker in ["class=\"imported\"", "Local notes", "class=\"origin\""] {
        assert!(!native.contains(marker), "{marker}: {native}");
    }
}

// ── TC-TRS-OVERLAY-013: the importer contract ───────────────────────────────────────────────────────────

/// A model with a root package and the feature `FEAT-FA`, and nothing imported yet.
fn contract_fx() -> Fx {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("syscribe-overlay-contract-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    let fx = Fx { dir };
    fx.write("_index.md", "---\ntype: Package\nname: Root\n---\n");
    fx.write("Features/FA.md", "---\ntype: FeatureDef\nid: FEAT-FA\nname: FA\n---\n");
    fx
}

const DNG_TEXT_1: &str = "The system shall boot within 2 s.";
const DNG_TEXT_2: &str = "The system shall show telltales.";

/// Package `Supplier` written by hand, as another importer would under the contract: `importedFrom: dng`, base
/// files with only type, id, name, extRef and the body, and no `origin:` block.
fn hand_written(fx: &Fx) {
    fx.write("Supplier/_index.md", "---\ntype: Package\nname: Supplier\nimportedFrom: dng\n---\n");
    for (id, name, ext, text) in [("REQ-DNG-001", "Boot time", "4521", DNG_TEXT_1), ("REQ-DNG-002", "Telltales", "4522", DNG_TEXT_2)] {
        fx.write(&format!("Supplier/{id}.md"), &format!("---\ntype: Requirement\nid: {id}\nname: {name}\nextRef:\n- reqif:{ext}\n---\n\n{text}\n"));
    }
}

/// The same two requirements as a ReqIF document.
fn dng_reqif() -> String {
    let obj = |so: &str, ext: &str, name: &str, text: &str| {
        format!(
            "<SPEC-OBJECT IDENTIFIER=\"{so}\"><TYPE><SPEC-OBJECT-TYPE-REF>T-REQ</SPEC-OBJECT-TYPE-REF></TYPE><VALUES>\
             <ATTRIBUTE-VALUE-STRING THE-VALUE=\"{ext}\"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-ID</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>\
             <ATTRIBUTE-VALUE-STRING THE-VALUE=\"{name}\"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-NAME</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>\
             <ATTRIBUTE-VALUE-STRING THE-VALUE=\"{text}\"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>A-TEXT</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>\
             </VALUES></SPEC-OBJECT>"
        )
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<REQ-IF xmlns=\"http://www.omg.org/spec/ReqIF/20110401/reqif.xsd\"><CORE-CONTENT><REQ-IF-CONTENT>\
         <SPEC-TYPES><SPEC-OBJECT-TYPE IDENTIFIER=\"T-REQ\" LONG-NAME=\"Requirement\"><SPEC-ATTRIBUTES>\
         <ATTRIBUTE-DEFINITION-STRING IDENTIFIER=\"A-ID\" LONG-NAME=\"ReqIF.ForeignID\"/>\
         <ATTRIBUTE-DEFINITION-STRING IDENTIFIER=\"A-NAME\" LONG-NAME=\"ReqIF.Name\"/>\
         <ATTRIBUTE-DEFINITION-STRING IDENTIFIER=\"A-TEXT\" LONG-NAME=\"ReqIF.Text\"/>\
         </SPEC-ATTRIBUTES></SPEC-OBJECT-TYPE></SPEC-TYPES><SPEC-OBJECTS>{}{}</SPEC-OBJECTS></REQ-IF-CONTENT></CORE-CONTENT></REQ-IF>",
        obj("so-1", "4521", "Boot time", DNG_TEXT_1),
        obj("so-2", "4522", "Telltales", DNG_TEXT_2)
    )
}

#[test]
fn tc013_a_hand_written_imported_package_is_accepted() {
    let fx = contract_fx();
    hand_written(&fx);
    let (o, c) = fx.run(&["validate"]);
    assert_eq!(c, 0, "{o}");
    assert!(overlay_codes(&fx.findings()).is_empty(), "{:?}", fx.findings());
    let (o, _) = fx.run(&["show", "REQ-DNG-001"]);
    assert!(o.contains("dng"), "the label is shown as provenance: {o}");
}

#[test]
fn tc013_it_supports_overlays_and_change_detection() {
    let fx = contract_fx();
    hand_written(&fx);
    let (o, c) = fx.run(&["applies-when", "REQ-DNG-001", "--set", "FEAT-FA"]);
    assert_eq!(c, 0, "{o}");
    let (o, c) = fx.run(&["set", "REQ-DNG-001", "status=approved"]);
    assert_eq!(c, 0, "{o}");
    let ov = fx.read("Overlays/Supplier/REQ-DNG-001.md");
    assert!(ov.contains("overlays: REQ-DNG-001") && ov.contains(&format!("baseHash: {}", fx.base_hash("REQ-DNG-001"))), "{ov}");
    assert!(ov.contains("appliesWhen: FEAT-FA") && ov.contains("status: approved"), "{ov}");
    assert!(!fx.findings().iter().any(|(c, _, _)| c == "W570"));
    fx.write("Supplier/REQ-DNG-001.md", &fx.read("Supplier/REQ-DNG-001.md").replace("2 s", "3 s"));
    assert!(has(&fx.findings(), "W570", "Overlays/Supplier/REQ-DNG-001.md"), "{:?}", fx.findings());
}

#[test]
fn tc013_behaviour_does_not_depend_on_the_writer() {
    // A: written by import-reqif (label reqif, origin, seeded overlays). B: written by hand (label dng, no origin),
    // with A's overlays copied verbatim — an outside importer writes no overlay, people do.
    let a = contract_fx();
    let doc = a.dir.join("dng.reqif");
    std::fs::write(&doc, dng_reqif()).unwrap();
    let (o, c) = a.run(&["import-reqif", doc.to_str().unwrap(), "--into", "Supplier", "--id-prefix", "REQ-DNG"]);
    assert_eq!(c, 0, "{o}");
    let b = contract_fx();
    hand_written(&b);
    for id in ["REQ-DNG-001", "REQ-DNG-002"] {
        let rel = format!("Overlays/Supplier/{id}.md");
        b.write(&rel, &a.read(&rel));
        assert_eq!(a.base_hash(id), b.base_hash(id), "baseHash does not depend on the writer ({id})");
    }
    for fx in [&a, &b] {
        assert_eq!(fx.run(&["applies-when", "REQ-DNG-001", "--set", "FEAT-FA"]).1, 0);
        assert_eq!(fx.run(&["set", "REQ-DNG-001", "status=approved"]).1, 0);
        fx.write("Supplier/REQ-DNG-001.md", &fx.read("Supplier/REQ-DNG-001.md").replace("2 s", "3 s"));
    }
    let norm = |fx: &Fx, label: &str| {
        let mut f: Vec<(String, String, String)> = fx.findings().into_iter().map(|(c, p, m)| (c, p, m.replace(label, "<LABEL>"))).collect();
        f.sort();
        f
    };
    let (fa, fb) = (norm(&a, "reqif"), norm(&b, "dng"));
    assert!(has(&fa, "W570", "Overlays/Supplier/REQ-DNG-001.md"), "{fa:?}");
    assert_eq!(fa, fb);
    let element = |fx: &Fx, id: &str| {
        let mut mcp = common::Mcp::start(&fx.model());
        mcp.initialize();
        let v = mcp.call_tool("get_element", serde_json::json!({"ref": id, "detail": true}));
        let mut v: serde_json::Value = serde_json::from_str(&serde_json::to_string(&v).unwrap().replace(&fx.model().display().to_string(), "<MODEL>")).unwrap();
        let o = v.as_object_mut().unwrap();
        // apart from the label and origin (and the file hash, which covers them)
        for k in ["imported", "contentHash"] {
            o.remove(k);
        }
        if let Some(fo) = o.get_mut("fieldOrigins").and_then(|f| f.as_object_mut()) {
            fo.remove("origin");
        }
        if let Some(fm) = o.get_mut("frontmatter").and_then(|f| f.as_object_mut()) {
            fm.remove("origin");
        }
        v
    };
    for id in ["REQ-DNG-001", "REQ-DNG-002"] {
        assert_eq!(element(&a, id), element(&b, id), "{id}");
    }
}

#[test]
fn tc013_the_contract_is_in_the_spec() {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["spec", "import"]).output().unwrap();
    assert!(o.status.success());
    let spec = String::from_utf8_lossy(&o.stdout);
    let i = spec.find("## Importer contract").unwrap_or_else(|| panic!("no contract section: {spec}"));
    let section = &spec[i..];
    for rule in [
        "1. **Mark the package** with `importedFrom: <label>`",
        "2. **Write only source-owned fields**",
        "3. **Keep ids stable**",
        "4. **Never reuse an id that an overlay names**",
        "5. **Write nothing outside its `importedFrom:` subtree**",
    ] {
        assert!(section.contains(rule), "{rule}: {section}");
    }
    let toc = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["spec"]).output().unwrap();
    assert!(String::from_utf8_lossy(&toc.stdout).contains("`syscribe spec import`"));
}

// ── TC-TRS-OVERLAY-014 (discoverability) ─────────────────────────────────────

/// Run the binary with no model (`template`, `help`, `explain`, `--agent-instructions` need none).
fn cli(args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

fn workspace_file(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

const OVERLAY_CODES: &[&str] = &["E570", "E571", "E572", "E573", "E574", "W570", "W571", "W572"];

#[test]
fn tc014_template_and_help_name_overlays_and_base_hash() {
    let (t, c) = cli(&["template", "Overlay"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("type: Overlay") && t.contains("overlays:") && t.contains("baseHash:"), "{t}");
    assert_eq!(cli(&["template", "overlay"]).0, t, "the type name is case-insensitive");

    let (h, c) = cli(&["help", "Overlay"]);
    assert_eq!(c, 0, "{h}");
    assert!(h.contains("overlays:") && h.contains("baseHash"), "{h}");
    // the source-owned / local split
    assert!(h.contains("Source-owned") && h.contains("Local"), "{h}");
    for f in ["`type`", "`id`", "`name`", "`extRef`", "`sourceStatus`", "`origin"] {
        assert!(h.contains(f), "{f} missing from help Overlay: {h}");
    }
    // every code, in the codes section
    let codes = &h[h.find("## VALIDATION CODES").unwrap_or_else(|| panic!("no codes section: {h}"))..];
    for code in OVERLAY_CODES {
        assert!(codes.contains(code), "{code} missing from help Overlay's codes: {h}");
    }
    // the commands that act on an overlay, and the field schema
    for cmd in ["    overlay ", "    set ", "    applies-when ", "    import-reqif "] {
        assert!(h.contains(cmd), "{cmd:?} missing: {h}");
    }
    assert!(h.contains("overlays") && h.contains("required"), "{h}");
    // `help overlay` (lower case) stays the command page
    assert!(cli(&["help", "overlay"]).0.starts_with("# overlay — "));
    // importedFrom is documented as a Package field
    let (p, _) = cli(&["help", "Package"]);
    assert!(p.contains("importedFrom: <label>"), "{p}");
    let (f, _) = cli(&["spec", "fields"]);
    for field in ["`importedFrom`", "`sourceStatus`", "`origin`", "`overlays`", "`baseHash`", "`[overlays]`"] {
        assert!(f.contains(field), "{field} missing from spec fields");
    }
}

#[test]
fn tc014_search_and_tasks() {
    for kw in ["overlay", "imported"] {
        let (s, c) = cli(&["help", "--search", kw]);
        assert_eq!(c, 0, "{s}");
        assert!(s.contains("  overlay "), "help --search {kw}: no hit for the overlay command: {s}");
    }
    let (s, _) = cli(&["help", "--search", "overlay"]);
    assert!(s.contains("Overlay") && s.contains("[type]"), "the Overlay type page is a hit: {s}");
    let (t, c) = cli(&["help", "tasks"]);
    assert_eq!(c, 0);
    let lower = t.to_lowercase();
    assert!(lower.contains("annotate an imported requirement"), "{t}");
    assert!(lower.contains("adopt an existing import") && t.contains("--adopt"), "{t}");
    assert!(t.contains("overlay accept"), "{t}");
}

#[test]
fn tc014_every_code_is_explained_and_catalogued() {
    let catalogue = workspace_file("prompts/spec/validation.md");
    let rules = workspace_file("docs/validation/rules.md");
    for code in OVERLAY_CODES {
        let (e, c) = cli(&["explain", code]);
        assert_eq!(c, 0, "explain {code}: {e}");
        let body = e.lines().skip(1).collect::<Vec<_>>().join("\n");
        assert!(body.trim().len() > 20, "explain {code} is empty: {e}");
        assert!(catalogue.contains(&format!("| `{code}` |")), "{code} has no row in prompts/spec/validation.md");
        let row = format!("| <a id=\"{}\"></a>{code} |", code.to_lowercase());
        assert!(rules.contains(&row) || rules.contains(&format!("| {code} |")), "{code} has no row in docs/validation/rules.md");
    }
}

#[test]
fn tc014_agent_guidance_says_never_edit_an_imported_file_and_use_set() {
    let (a, c) = cli(&["--agent-instructions"]);
    assert_eq!(c, 0);
    assert!(a.contains("Never edit a file under an `importedFrom:` package"), "authoring prompt");
    let i = a.find("Never edit a file under an `importedFrom:` package").unwrap();
    let para = &a[i..i + a[i..].find("\n\n").unwrap_or(a.len() - i)];
    assert!(para.contains("**`set`**") && para.contains("write the overlay"), "{para}");
    assert!(para.contains("W570") && para.contains("overlay accept"), "{para}");

    // The generated model guide says it only for a model with imported packages.
    let fx = Fx::new();
    let (g, c) = fx.run(&["agent-guide"]);
    assert_eq!(c, 0, "{g}");
    assert!(g.contains("Never edit a file under an `importedFrom:` package (here: `reqif`)"), "{g}");
    assert!(g.contains("set <id>") && g.contains("overlay accept <id>"), "{g}");
    let (j, _) = fx.run(&["agent-guide", "--format", "json", "--sections", "rules"]);
    assert!(j.contains("importedFrom"), "{j}");
    fx.remove("Imported/_index.md");
    fx.write("Imported/_index.md", "---\ntype: Package\nname: Imported\n---\n");
    let (g, _) = fx.run(&["agent-guide"]);
    assert!(!g.contains("importedFrom"), "a model without imported packages is unchanged: {g}");
}

#[test]
fn tc014_the_worked_example_validates() {
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reqif-overlay/model");
    let run = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&model).args(args).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
    };
    let (v, c) = run(&["validate"]);
    assert_eq!(c, 0, "{v}");
    assert!(v.starts_with("0 errors"), "{v}");
    for conf in ["CONF-NORDIC", "CONF-BASE"] {
        let (v, c) = run(&["validate", "--config", conf]);
        assert_eq!(c, 0, "{conf}: {v}");
    }
    // three imported requirements, every overlay current (W570 would gate otherwise)
    let (l, _) = run(&["overlay", "list"]);
    assert_eq!(l.matches("current").count(), 3, "{l}");
    let (v, c) = run(&["validate", "--deny", "W570"]);
    assert_eq!(c, 0, "{v}");
    // what the example demonstrates: an approved, derived, verified, satisfied imported requirement
    let (s, _) = run(&["show", "REQ-OEM-001"]);
    assert!(s.contains("| **importedFrom** | reqif") && s.contains("approved (overlay)") && s.contains("## Local notes"), "{s}");
    let (w, _) = run(&["who-verifies", "REQ-OEM-001"]);
    assert!(w.contains("TC-HMI-001"), "{w}");
    let (t, _) = run(&["trace", "REQ-STK-001"]);
    assert!(t.contains("REQ-OEM-001"), "{t}");
    // and a product-line condition carried by an overlay
    let (base, _) = run(&["list", "Requirement", "--config", "CONF-BASE"]);
    let (nordic, _) = run(&["list", "Requirement", "--config", "CONF-NORDIC"]);
    assert!(!base.contains("REQ-OEM-002") && nordic.contains("REQ-OEM-002"), "{base}\n{nordic}");
}
