//! Imported read-only requirements with local overlays — phase 1 (ADR-SYS-OVERLAY-001,
//! REQ-TRS-OVERLAY-001..007, TC-TRS-OVERLAY-001..007).
//!
//! Each test builds a temp model with an `importedFrom: reqif` package `Imported`
//! (base files `REQ-IMP-001`, nested `Imported::Sub::REQ-IMP-002`) and overlays under
//! `Overlays/`, runs the binary and inspects `validate --json`. Test names are
//! `tc<NNN>_<scenario>`. Scenarios that need a later-phase command (the write guard,
//! `overlay list|accept|show`, `show`/MCP provenance) are left for those phases.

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
