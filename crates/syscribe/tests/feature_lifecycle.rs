//! GH #620 item 3, `ADR-SYS-FEATLIFE-001`: the lifecycle of a feature in the catalogue.
//!
//! - TC-TRS-FEATLIFE-001 (REQ-TRS-FEATLIFE-001): `status:` on a `FeatureDef` and a `featureTree:` entry, `E007`,
//!   the two forms alike, no inheritance.
//! - TC-TRS-FEATLIFE-002 (REQ-TRS-FEATLIFE-002): `replacedBy:` and `E258`, the deprecation chain.
//! - TC-TRS-FEATLIFE-003 (REQ-TRS-FEATLIFE-003): `W236`, `W237`, `E246` over the effective selection.
//! - TC-TRS-FEATLIFE-004 (REQ-TRS-FEATLIFE-004): a retired feature is deselected in every analysis.
//! - TC-TRS-FEATLIFE-005 (REQ-TRS-FEATLIFE-005): `W241` for what a retirement makes dead.
//! - TC-TRS-FEATLIFE-006 (REQ-TRS-FEATLIFE-006): readers, the generator contract, `W011`/`W024`, `set`.
//!
//! The fixture is written here: two independent optional features `Camera` (with an optional child `Zoom`) and
//! `Logger`, a third `Radio`, an approved Configuration and a generator alias so `--print-request` works.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

struct Fx {
    root: PathBuf,
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn feature(id: &str, name: &str, extra: &str) -> String {
    format!("---\ntype: FeatureDef\nid: {id}\nname: {name}\ngroupKind: optional\n{extra}---\n\nThe {name} feature.\n")
}

fn configuration(id: &str, status: &str, features: &[(&str, bool)]) -> String {
    let sel: String = features.iter().map(|(f, v)| format!("  {f}: {v}\n")).collect();
    format!("---\ntype: Configuration\nid: {id}\nname: \"Product {id}\"\nstatus: {status}\nfeatureModel: Features\nfeatures:\n{sel}---\n\nA product.\n")
}

impl Fx {
    fn new(tag: &str) -> Fx {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-featlife-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        let fx = Fx { root };
        fx.write("_index.md", "---\ntype: Package\nname: Shop\n---\n\nA small product line.\n");
        fx.write(".syscribe.toml", "[plugins.gen]\nkind = \"generator\"\ncommand = \"true\"\n");
        fx.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nThe catalogue.\n");
        fx.write("Features/Camera.md", &feature("FEAT-CAMERA", "Camera", ""));
        fx.write("Features/Camera/Zoom.md", &feature("FEAT-ZOOM", "Zoom", ""));
        fx.write("Features/Logger.md", &feature("FEAT-LOGGER", "Logger", ""));
        fx.write("Configurations/_index.md", "---\ntype: Package\nname: Configurations\n---\n\nThe products.\n");
        fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "approved", &[("FEAT-CAMERA", true), ("FEAT-ZOOM", false), ("FEAT-LOGGER", true)]));
        fx
    }

    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap()
    }

    fn remove(&self, rel: &str) {
        std::fs::remove_file(self.root.join(rel)).unwrap();
    }

    /// Add `line` to the frontmatter of `rel`, after its `type:` line.
    fn add(&self, rel: &str, line: &str) {
        let t = self.read(rel);
        let i = t.find('\n').unwrap() + 1;
        let j = t[i..].find('\n').unwrap() + i + 1;
        self.write(rel, &format!("{}{}\n{}", &t[..j], line, &t[j..]));
    }

    fn out(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string(), o.status.code().unwrap_or(-1))
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let (o, e, c) = self.out(args);
        (format!("{o}{e}"), c)
    }

    fn json(&self, args: &[&str]) -> Value {
        let (s, e, _) = self.out(args);
        serde_json::from_str(&s).unwrap_or_else(|x| panic!("{args:?}: not JSON ({x}): {s}{e}"))
    }

    /// `validate --json` findings as (code, file name, message).
    fn findings(&self) -> Vec<(String, String, String)> {
        Self::rows(&self.json(&["validate", "--json"]))
    }

    /// `feature-check --deep --json` findings as (code, file name, message).
    fn deep(&self) -> Vec<(String, String, String)> {
        Self::rows(&self.json(&["feature-check", "--deep", "--json"])["findings"])
    }

    fn rows(v: &Value) -> Vec<(String, String, String)> {
        v.as_array()
            .unwrap_or_else(|| panic!("not a findings array: {v}"))
            .iter()
            .map(|f| {
                let file = f["file"].as_str().unwrap_or("");
                let base = Path::new(file).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                (f["code"].as_str().unwrap().to_string(), base, f["message"].as_str().unwrap_or("").to_string())
            })
            .collect()
    }

    fn count(&self) -> usize {
        let (o, _) = self.run(&["feature-check", "--count"]);
        let line = o.lines().find(|l| l.starts_with("Valid configurations:")).unwrap_or_else(|| panic!("no count in {o}"));
        line.trim_start_matches("Valid configurations:").trim().parse().unwrap()
    }
}

fn codes(f: &[(String, String, String)], code: &str) -> Vec<(String, String, String)> {
    f.iter().filter(|(c, _, _)| c == code).cloned().collect()
}

fn has(f: &[(String, String, String)], code: &str, file: &str) -> bool {
    f.iter().any(|(c, fl, _)| c == code && fl == file)
}

// ── TC-TRS-FEATLIFE-001 ─────────────────────────────────────────────────────

#[test]
fn tc_featlife_001_status_vocabulary_and_two_forms() {
    let fx = Fx::new("vocab");
    assert!(fx.findings().is_empty(), "baseline fixture is clean: {:?}", fx.findings());

    for s in ["proposed", "active", "deprecated"] {
        fx.write("Features/Logger.md", &feature("FEAT-LOGGER", "Logger", &format!("status: {s}\n")));
        let f = fx.findings();
        assert!(!f.iter().any(|(_, file, _)| file == "Logger.md"), "status: {s} raises nothing on the feature: {f:?}");
    }

    fx.write("Features/Logger.md", &feature("FEAT-LOGGER", "Logger", "status: obsolete\n"));
    let e007 = codes(&fx.findings(), "E007");
    assert_eq!(e007.len(), 1, "{e007:?}");
    assert_eq!(e007[0].1, "Logger.md");
    for v in ["proposed", "active", "deprecated", "retired"] {
        assert!(e007[0].2.contains(v), "E007 names the four values: {}", e007[0].2);
    }
}

#[test]
fn tc_featlife_001_feature_tree_entry_is_treated_like_a_file() {
    // File form: Camera retired, Zoom under it.
    let files = Fx::new("form-file");
    files.add("Features/Camera.md", "status: retired");
    files.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "approved", &[("FEAT-LOGGER", true)]));

    // Sheet form: the same catalogue as one FeatureModel.
    let sheet = Fx::new("form-sheet");
    for f in ["Features/_index.md", "Features/Camera.md", "Features/Camera/Zoom.md", "Features/Logger.md"] {
        sheet.remove(f);
    }
    sheet.write(
        "Features.md",
        "---\ntype: FeatureModel\nname: Features\nfeatureTree:\n  - name: Camera\n    id: FEAT-CAMERA\n    groupKind: optional\n    status: retired\n  - name: Camera.Zoom\n    id: FEAT-ZOOM\n    groupKind: optional\n  - name: Logger\n    id: FEAT-LOGGER\n    groupKind: optional\n---\n\nThe catalogue.\n",
    );
    sheet.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "approved", &[("FEAT-LOGGER", true)]));

    let key = |f: Vec<(String, String, String)>| {
        let mut v: Vec<String> = f.into_iter().map(|(c, _, m)| format!("{c} {}", m.contains("Zoom"))).collect();
        v.sort();
        v
    };
    let (vf, vs) = (key(files.findings()), key(sheet.findings()));
    assert_eq!(vf, vs, "validate treats both forms alike");
    assert!(vf.contains(&"W241 true".to_string()), "the child of the retired feature is W241: {vf:?}");
    let (df, ds) = (key(files.deep()), key(sheet.deep()));
    assert_eq!(df, ds, "feature-check --deep treats both forms alike");
    assert_eq!(files.count(), sheet.count());
    assert_eq!(files.count(), 2, "Camera and Zoom are out of every product");
}

#[test]
fn tc_featlife_001_status_is_not_inherited() {
    let fx = Fx::new("own");
    fx.add("Features/Camera.md", "status: deprecated");
    let zoom = fx.json(&["feature", "FEAT-ZOOM", "--json"]);
    assert!(zoom.get("lifecycle").is_none(), "the child stays active: {zoom}");
    let cam = fx.json(&["feature", "FEAT-CAMERA", "--json"]);
    assert_eq!(cam["lifecycle"]["status"], "deprecated", "{cam}");
}

// ── TC-TRS-FEATLIFE-002 ─────────────────────────────────────────────────────

#[test]
fn tc_featlife_002_replaced_by() {
    let fx = Fx::new("replaced");
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "draft", &[("FEAT-LOGGER", true)]));
    fx.add("Features/Camera.md", "status: deprecated\nreplacedBy: [FEAT-LOGGER]");
    let f = fx.findings();
    assert!(codes(&f, "E258").is_empty() && codes(&f, "W047").is_empty(), "a resolving replacement is clean: {f:?}");

    let e258 = |fx: &Fx| codes(&fx.findings(), "E258");
    for (what, line) in [
        ("unknown", "status: deprecated\nreplacedBy: FEAT-NOPE"),
        ("self", "status: deprecated\nreplacedBy: FEAT-CAMERA"),
        ("not a feature", "status: deprecated\nreplacedBy: Configurations::CONF-SHOP-ONE"),
        ("on an active feature", "replacedBy: [FEAT-LOGGER]"),
        ("on a proposed feature", "status: proposed\nreplacedBy: [FEAT-LOGGER]"),
    ] {
        fx.write("Features/Camera.md", &feature("FEAT-CAMERA", "Camera", &format!("{line}\n")));
        let e = e258(&fx);
        assert_eq!(e.len(), 1, "{what}: {e:?}");
        assert_eq!(e[0].1, "Camera.md", "{what}");
    }
    // A retired replacement.
    fx.write("Features/Logger.md", &feature("FEAT-LOGGER", "Logger", "status: retired\n"));
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "draft", &[("FEAT-ZOOM", false)]));
    fx.write("Features/Camera.md", &feature("FEAT-CAMERA", "Camera", "status: deprecated\nreplacedBy: FEAT-LOGGER\n"));
    assert_eq!(e258(&fx).len(), 1, "a retired replacement is E258");
}

#[test]
fn tc_featlife_002_replacement_chain() {
    let fx = Fx::new("chain");
    fx.write("Features/Radio.md", &feature("FEAT-RADIO", "Radio", ""));
    fx.write("Features/Logger.md", &feature("FEAT-LOGGER", "Logger", "status: deprecated\nreplacedBy: FEAT-RADIO\n"));
    fx.add("Features/Camera.md", "status: deprecated\nreplacedBy: FEAT-LOGGER");
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "draft", &[("FEAT-RADIO", true)]));
    assert!(codes(&fx.findings(), "E258").is_empty(), "a deprecated replacement is allowed");
    let cam = fx.json(&["feature", "FEAT-CAMERA", "--json"]);
    assert_eq!(cam["lifecycle"]["replacedBy"], serde_json::json!(["Features::Logger"]), "{cam}");
    assert_eq!(cam["lifecycle"]["replacement"], serde_json::json!(["Features::Radio"]), "the active end of the chain: {cam}");
    let (o, _) = fx.run(&["feature", "FEAT-CAMERA"]);
    assert!(o.contains("Features::Radio"), "the text card names the end of the chain: {o}");
}

#[test]
fn tc_featlife_002_tree_path_in_replaced_by() {
    let fx = Fx::new("tree-path");
    for f in ["Features/_index.md", "Features/Camera.md", "Features/Camera/Zoom.md", "Features/Logger.md"] {
        fx.remove(f);
    }
    fx.write(
        "Features.md",
        "---\ntype: FeatureModel\nname: Features\nfeatureTree:\n  - name: Camera\n    id: FEAT-CAMERA\n    groupKind: optional\n    status: deprecated\n    replacedBy: Optics.Lens\n  - name: Camera.Zoom\n    id: FEAT-ZOOM\n    groupKind: optional\n  - name: Logger\n    id: FEAT-LOGGER\n    groupKind: optional\n  - name: Optics\n    groupKind: optional\n  - name: Optics.Lens\n    groupKind: optional\n---\n\nThe catalogue.\n",
    );
    let f = fx.findings();
    assert!(codes(&f, "E258").is_empty(), "a dotted path within the sheet resolves: {f:?}");
    let cam = fx.json(&["feature", "FEAT-CAMERA", "--json"]);
    assert_eq!(cam["lifecycle"]["replacedBy"], serde_json::json!(["Features::Optics::Lens"]), "{cam}");
}

// ── TC-TRS-FEATLIFE-003 ─────────────────────────────────────────────────────

#[test]
fn tc_featlife_003_deprecated_proposed_retired_in_configurations() {
    let fx = Fx::new("configs");
    fx.add("Features/Camera.md", "status: deprecated\nreplacedBy: FEAT-LOGGER");
    let w = codes(&fx.findings(), "W236");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].1, "CONF-SHOP-ONE.md");
    assert!(w[0].2.contains("Features::Camera") && w[0].2.contains("Features::Logger"), "names the feature and the replacement: {}", w[0].2);
    let (_, code) = fx.run(&["validate", "--deny", "W236"]);
    assert_eq!(code, 2, "W236 is gateable");

    for (status, expect) in [("draft", 0), ("review", 1), ("released", 1), ("retired", 0)] {
        fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", status, &[("FEAT-CAMERA", true), ("FEAT-ZOOM", false), ("FEAT-LOGGER", true)]));
        assert_eq!(codes(&fx.findings(), "W236").len(), expect, "W236 on a {status} Configuration");
    }

    // Implied: a released Configuration names only the child of the deprecated parent.
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "released", &[("FEAT-ZOOM", true), ("FEAT-LOGGER", true)]));
    let w = codes(&fx.findings(), "W236");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].2.contains("Features::Camera") && w[0].2.contains("Features::Camera::Zoom"), "names the parent and the child that implies it: {}", w[0].2);

    // Proposed.
    fx.write("Features/Camera.md", &feature("FEAT-CAMERA", "Camera", "status: proposed\n"));
    for (status, expect) in [("draft", 0), ("review", 0), ("approved", 1), ("released", 1), ("retired", 0)] {
        fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", status, &[("FEAT-CAMERA", true), ("FEAT-ZOOM", false), ("FEAT-LOGGER", true)]));
        let f = fx.findings();
        assert_eq!(codes(&f, "W237").len(), expect, "W237 on a {status} Configuration: {f:?}");
        assert!(codes(&f, "W236").is_empty());
    }

    // Retired.
    fx.write("Features/Camera.md", &feature("FEAT-CAMERA", "Camera", "status: retired\n"));
    fx.write("Features/Camera/Zoom.md", &feature("FEAT-ZOOM", "Zoom", "status: retired\n"));
    for (status, expect) in [("draft", 1), ("approved", 1), ("retired", 0)] {
        fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", status, &[("FEAT-CAMERA", true), ("FEAT-ZOOM", false), ("FEAT-LOGGER", true)]));
        let e = codes(&fx.findings(), "E246");
        assert_eq!(e.len(), expect, "E246 on a {status} Configuration: {e:?}");
    }
    // A deselected retired feature is no finding.
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "approved", &[("FEAT-CAMERA", false), ("FEAT-LOGGER", true)]));
    assert!(codes(&fx.findings(), "E246").is_empty());
}

// ── TC-TRS-FEATLIFE-004 ─────────────────────────────────────────────────────

#[test]
fn tc_featlife_004_retired_feature_is_deselected_in_analysis() {
    let fx = Fx::new("analysis");
    fx.remove("Features/Camera/Zoom.md");
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "draft", &[("FEAT-LOGGER", true)]));
    assert_eq!(fx.count(), 4);
    for s in ["proposed", "deprecated"] {
        fx.write("Features/Camera.md", &feature("FEAT-CAMERA", "Camera", &format!("status: {s}\n")));
        assert_eq!(fx.count(), 4, "{s} changes no analysis");
    }
    fx.write("Features/Camera.md", &feature("FEAT-CAMERA", "Camera", "status: retired\n"));
    assert_eq!(fx.count(), 2, "the retired feature is in no product");

    let deep = fx.deep();
    assert!(codes(&deep, "E224").is_empty(), "a retired feature is not reported dead: {deep:?}");
    let doc = fx.json(&["feature-check", "--deep", "--json"]);
    assert!(!doc["deadFeatures"].as_array().unwrap().iter().any(|v| v == "Features::Camera"), "{doc}");

    // configure: the draft Configuration leaves Camera open; it is no free choice.
    let c = fx.json(&["configure", "CONF-SHOP-ONE", "--json"]);
    let free: Vec<&str> = c["free"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(!free.contains(&"Features::Camera"), "{c}");
    assert_eq!(c["retired"], serde_json::json!(["Features::Camera"]), "configure marks the retired feature: {c}");
    let (o, _) = fx.run(&["configure", "CONF-SHOP-ONE"]);
    assert!(o.contains("retired"), "the text output marks it: {o}");

    // REQ-TRS-FEATLIFE-004 #once / #configure: a Configuration selecting the retired feature is E246 and nothing
    // else; configure reports it unsatisfiable, naming the retirement.
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "approved", &[("FEAT-CAMERA", true), ("FEAT-LOGGER", true)]));
    let deep = fx.deep();
    assert!(codes(&deep, "E225").is_empty(), "the selection is reported once, as E246: {deep:?}");
    let c = fx.json(&["configure", "CONF-SHOP-ONE", "--json"]);
    assert_eq!(c["satisfiable"], false, "{c}");
    let conflict = c["explanation"].to_string();
    assert!(conflict.contains("Features::Camera' is retired"), "{c}");
}

// ── TC-TRS-FEATLIFE-005 ─────────────────────────────────────────────────────

#[test]
fn tc_featlife_005_what_a_retirement_makes_dead() {
    let fx = Fx::new("dead");
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "approved", &[("FEAT-LOGGER", true)]));
    fx.write("Features/Radio.md", &feature("FEAT-RADIO", "Radio", "requires: [FEAT-CAMERA]\n"));
    fx.write("Design/_index.md", "---\ntype: Package\nname: Design\n---\n\nThe design.\n");
    fx.write("Design/CamDriver.md", "---\ntype: PartDef\nname: CamDriver\nappliesWhen: FEAT-CAMERA\n---\n\nDrives the camera.\n");
    fx.write("Design/Either.md", "---\ntype: PartDef\nname: Either\nappliesWhen: \"FEAT-CAMERA or FEAT-LOGGER\"\n---\n\nCamera or logger.\n");
    assert!(codes(&fx.findings(), "W241").is_empty(), "nothing before a retirement");

    // Deprecated: nothing on the dependants.
    fx.add("Features/Camera.md", "status: deprecated");
    assert!(codes(&fx.findings(), "W241").is_empty(), "a deprecated feature raises nothing on its dependants");

    fx.write("Features/Camera.md", &feature("FEAT-CAMERA", "Camera", "status: retired\n"));
    let f = fx.findings();
    let w = codes(&f, "W241");
    for file in ["Zoom.md", "Radio.md", "CamDriver.md"] {
        let row = w.iter().find(|(_, fl, _)| fl == file).unwrap_or_else(|| panic!("W241 on {file}: {w:?}"));
        assert!(row.2.contains("Features::Camera"), "names the retired feature: {}", row.2);
    }
    assert!(!has(&f, "W241", "Either.md"), "an element still active with another feature is silent");
    assert_eq!(w.len(), 3, "{w:?}");

    // feature-check --deep: W241 in place of E224 and W021.
    let deep = fx.deep();
    assert!(codes(&deep, "E224").is_empty(), "{deep:?}");
    assert!(codes(&deep, "W021").is_empty(), "{deep:?}");
    for file in ["Zoom.md", "Radio.md", "CamDriver.md"] {
        assert!(has(&deep, "W241", file), "deep W241 on {file}: {deep:?}");
    }

    // Retiring the child clears its own finding.
    fx.write("Features/Camera/Zoom.md", &feature("FEAT-ZOOM", "Zoom", "status: retired\n"));
    let f = fx.findings();
    assert!(!has(&f, "W241", "Zoom.md"), "{f:?}");

    // A draft element raises no W241.
    fx.write("Design/CamDriver.md", "---\ntype: PartDef\nname: CamDriver\nstatus: draft\nappliesWhen: FEAT-CAMERA\n---\n\nDrives the camera.\n");
    let f = fx.findings();
    assert!(!has(&f, "W241", "CamDriver.md"), "draft-suppressed: {f:?}");
    assert!(!has(&fx.deep(), "W241", "CamDriver.md"), "draft-suppressed in --deep");
}

// ── TC-TRS-FEATLIFE-006 ─────────────────────────────────────────────────────

#[test]
fn tc_featlife_006_feature_and_show_and_features() {
    let fx = Fx::new("readers");
    fx.write("Configurations/CONF-SHOP-TWO.md", &configuration("CONF-SHOP-TWO", "draft", &[("FEAT-CAMERA", true)]));
    fx.add("Features/Camera.md", "status: deprecated\nreplacedBy: FEAT-LOGGER");

    let cam = fx.json(&["feature", "FEAT-CAMERA", "--json"]);
    assert_eq!(cam["lifecycle"]["status"], "deprecated");
    assert_eq!(cam["lifecycle"]["replacedBy"], serde_json::json!(["Features::Logger"]));
    assert_eq!(cam["lifecycle"]["selectedBy"]["approved"], serde_json::json!(["CONF-SHOP-ONE"]), "{cam}");
    assert_eq!(cam["lifecycle"]["selectedBy"]["draft"], serde_json::json!(["CONF-SHOP-TWO"]), "{cam}");
    let (o, _) = fx.run(&["feature", "FEAT-CAMERA"]);
    assert!(o.contains("status: deprecated") && o.contains("Features::Logger"), "{o}");
    assert!(o.contains("approved: CONF-SHOP-ONE"), "Configurations grouped by status: {o}");

    let (o, _) = fx.run(&["show", "FEAT-CAMERA"]);
    assert!(o.contains("deprecated") && o.contains("Features::Logger") && o.contains("CONF-SHOP-ONE"), "{o}");
    let s = fx.json(&["show", "FEAT-CAMERA", "--json"]);
    assert_eq!(s["lifecycle"]["status"], "deprecated", "{s}");

    let (o, _) = fx.run(&["features"]);
    let line = o.lines().find(|l| l.contains("- Features::Camera ")).unwrap();
    assert!(line.contains("[deprecated"), "{line}");
    assert!(!o.lines().find(|l| l.contains("- Features::Logger ")).unwrap().contains("deprecated"));
    let j = fx.json(&["features", "--json"]);
    let items = j["features"].as_array().unwrap();
    let get = |q: &str| items.iter().find(|i| i["qualifiedName"] == q).unwrap().clone();
    assert_eq!(get("Features::Camera")["lifecycle"]["status"], "deprecated");
    assert!(get("Features::Logger").get("lifecycle").is_none(), "omitted for an active feature");

    // An active feature's card has no lifecycle key.
    assert!(fx.json(&["feature", "FEAT-LOGGER", "--json"]).get("lifecycle").is_none());
}

#[test]
fn tc_featlife_006_generator_contract() {
    let fx = Fx::new("contract");
    let req = |fx: &Fx| fx.json(&["generate", "gen", "--print-request", "--config", "CONF-SHOP-ONE"])["variability"].clone();
    let before = req(&fx);
    assert!(before["features"].as_array().unwrap().iter().all(|f| f.get("lifecycle").is_none()), "no lifecycle key without a status");
    // An explicit `status: active` is the default: the contract and its hash do not change.
    fx.add("Features/Logger.md", "status: active");
    let active = req(&fx);
    assert_eq!(active["contractHash"], before["contractHash"]);

    fx.add("Features/Camera.md", "status: deprecated\nreplacedBy: FEAT-LOGGER");
    let v = req(&fx);
    let cam = v["features"].as_array().unwrap().iter().find(|f| f["qualifiedName"] == "Features::Camera").unwrap();
    assert_eq!(cam["lifecycle"], serde_json::json!({"status": "deprecated", "replacedBy": ["Features::Logger"]}), "{cam}");
    assert_ne!(v["contractHash"], before["contractHash"]);
    let schema = fx.out(&["schema", "generator-request"]).0;
    assert!(schema.contains("lifecycle"), "the published schema describes it");
}

#[test]
fn tc_featlife_006_orphan_checks_skip_a_retired_feature() {
    let fx = Fx::new("orphans");
    fx.write("Configurations/CONF-SHOP-ONE.md", &configuration("CONF-SHOP-ONE", "approved", &[("FEAT-LOGGER", true)]));
    fx.remove("Features/Camera/Zoom.md");
    let (o, _) = fx.run(&["feature-check"]);
    assert!(o.contains("W011") || o.contains("W024"), "the unselected Camera is an orphan while active: {o}");
    fx.add("Features/Camera.md", "status: retired");
    let (o, _) = fx.run(&["feature-check"]);
    assert!(!o.contains("W011") && !o.contains("W024"), "{o}");
}

#[test]
fn tc_featlife_006_set_status_and_replaced_by() {
    let fx = Fx::new("set");
    let before = fx.read("Features/Camera.md");
    let (o, code) = fx.run(&["set", "FEAT-CAMERA", "status=obsolete"]);
    assert_eq!(code, 1, "{o}");
    assert_eq!(fx.read("Features/Camera.md"), before, "nothing written");
    // replacedBy on an active feature is refused (E258).
    let (o, code) = fx.run(&["set", "FEAT-CAMERA", "replacedBy.add", "FEAT-LOGGER"]);
    assert_eq!(code, 1, "{o}");
    assert_eq!(fx.read("Features/Camera.md"), before);

    let (o, code) = fx.run(&["set", "FEAT-CAMERA", "status=deprecated"]);
    assert_eq!(code, 0, "{o}");
    assert!(fx.read("Features/Camera.md").contains("status: deprecated"));
    for bad in ["FEAT-NOPE", "FEAT-CAMERA", "CONF-SHOP-ONE"] {
        let now = fx.read("Features/Camera.md");
        let (o, code) = fx.run(&["set", "FEAT-CAMERA", "replacedBy.add", bad]);
        assert_eq!(code, 1, "{bad}: {o}");
        assert_eq!(fx.read("Features/Camera.md"), now, "{bad}: nothing written");
    }
    let (o, code) = fx.run(&["set", "FEAT-CAMERA", "replacedBy.add", "FEAT-LOGGER"]);
    assert_eq!(code, 0, "{o}");
    assert!(fx.read("Features/Camera.md").contains("FEAT-LOGGER"));
    assert!(codes(&fx.findings(), "E258").is_empty());
    // On another element type the field is not offered.
    let (o, code) = fx.run(&["set", "CONF-SHOP-ONE", "replacedBy.add", "FEAT-LOGGER"]);
    assert_eq!(code, 1, "{o}");
}

// ── TC-TRS-FEATLIFE-007 ─────────────────────────────────────────────────────
// REQ-TRS-FEATLIFE-001 #suspect: a lifecycle change of a feature (`status:`, `replacedBy:`) makes no trace link to it
// suspect; a normative change still does.

/// The fixture plus a design element linking `FEAT-CAMERA` through a custom link type, with every link baselined.
fn suspect_fixture(tag: &str) -> Fx {
    let fx = Fx::new(tag);
    fx.write(
        ".syscribe.toml",
        "[plugins.gen]\nkind = \"generator\"\ncommand = \"true\"\n\n[linkTypes.realizes]\ndescription = \"realises a feature\"\n",
    );
    fx.write("Design/_index.md", "---\ntype: Package\nname: Design\n---\n\nThe design.\n");
    fx.write("Design/CameraDriver.md", "---\ntype: PartDef\nname: CameraDriver\nlinks:\n  realizes: FEAT-CAMERA\n---\n\nDrives the camera.\n");
    let (o, code) = fx.run(&["suspect", "accept", "--all-unbaselined"]);
    assert_eq!(code, 0, "{o}");
    assert!(fx.read("Design/CameraDriver.md").contains("traceBaselines"), "the link is baselined");
    assert!(codes(&fx.findings(), "W090").is_empty(), "fresh baseline is current");
    fx
}

#[test]
fn tc_featlife_007_deprecating_a_feature_makes_no_link_suspect() {
    let fx = suspect_fixture("susdep");
    fx.add("Features/Camera.md", "status: deprecated");
    assert!(codes(&fx.findings(), "W090").is_empty(), "deprecate: {:?}", codes(&fx.findings(), "W090"));
    fx.add("Features/Camera.md", "replacedBy: [FEAT-LOGGER]");
    assert!(codes(&fx.findings(), "W090").is_empty(), "replacedBy: {:?}", codes(&fx.findings(), "W090"));
}

#[test]
fn tc_featlife_007_retiring_a_feature_makes_no_link_suspect() {
    let fx = suspect_fixture("susret");
    fx.add("Features/Camera.md", "status: proposed");
    assert!(codes(&fx.findings(), "W090").is_empty());
    let t = fx.read("Features/Camera.md").replace("status: proposed", "status: retired\nreplacedBy: FEAT-LOGGER");
    fx.write("Features/Camera.md", &t);
    assert!(codes(&fx.findings(), "W090").is_empty(), "retire: {:?}", codes(&fx.findings(), "W090"));
}

#[test]
fn tc_featlife_007_a_normative_change_to_a_feature_still_makes_links_suspect() {
    let fx = suspect_fixture("susnorm");
    fx.add("Features/Camera.md", "status: deprecated");
    let t = fx.read("Features/Camera.md").replace("groupKind: optional", "groupKind: optional\nrequires: [FEAT-LOGGER]");
    fx.write("Features/Camera.md", &t);
    let w = codes(&fx.findings(), "W090");
    assert_eq!(w.len(), 1, "a changed requires: is normative: {w:?}");
    assert_eq!(w[0].1, "CameraDriver.md");
    // The body is normative too.
    let fx = suspect_fixture("susbody");
    let t = fx.read("Features/Camera.md").replace("The Camera feature.", "The Camera feature, now with night mode.");
    fx.write("Features/Camera.md", &t);
    assert_eq!(codes(&fx.findings(), "W090").len(), 1);
}

#[test]
fn tc_featlife_007_other_types_keep_their_retiring_statuses() {
    // Scoped to FeatureDef: deprecating a Requirement still makes a link to it suspect (GH #251 review).
    let fx = suspect_fixture("susreq");
    fx.write("Reqs/REQ-SHOP-001.md", "---\ntype: Requirement\nid: REQ-SHOP-001\nname: \"Shop req\"\nstatus: draft\nreqDomain: software\nreqClass: system\n---\n\nThe shop shall sell 5 items per day.\n");
    fx.write("Design/Till.md", "---\ntype: PartDef\nname: Till\nlinks:\n  realizes: REQ-SHOP-001\n---\n\nA till.\n");
    let (o, code) = fx.run(&["suspect", "accept", "--all-unbaselined"]);
    assert_eq!(code, 0, "{o}");
    assert!(codes(&fx.findings(), "W090").is_empty());
    let t = fx.read("Reqs/REQ-SHOP-001.md").replace("status: draft", "status: deprecated");
    fx.write("Reqs/REQ-SHOP-001.md", &t);
    let w = codes(&fx.findings(), "W090");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].1, "Till.md");
}
