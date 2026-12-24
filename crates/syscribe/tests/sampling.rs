//! GH #620 item 1, `ADR-SYS-SAMPLE-001`: t-wise sampling of a product line.
//!
//! - TC-TRS-SAMPLE-001 (REQ-TRS-SAMPLE-001): the coverage report — universe, valid and covered tuples, read-only.
//! - TC-TRS-SAMPLE-002 (REQ-TRS-SAMPLE-002): proposals are valid products that complete the coverage, checked
//!   against a brute-force count on random small models; determinism under a fixed seed; the fixed point.
//! - TC-TRS-SAMPLE-003 (REQ-TRS-SAMPLE-003): `--write` writes draft Configurations through the guarded write.
//! - TC-TRS-SAMPLE-004 (REQ-TRS-SAMPLE-004): required parameters bound and repaired against `parameterConstraints:`.
//! - TC-TRS-SAMPLE-005 (REQ-TRS-SAMPLE-005): `--base` for staged chains and cross-tier consolidation.
//! - TC-TRS-SAMPLE-006 (REQ-TRS-SAMPLE-006): limits, `--max-configs`, `newSlices`.
//! - TC-TRS-SAMPLE-007 (REQ-TRS-SAMPLE-007): the opt-in `W255` gate of `validate`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(model: &Path, args: &[&str]) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(args).stdin(Stdio::null()).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
}

fn json(model: &Path, args: &[&str]) -> Value {
    let (o, e, c) = run(model, args);
    assert_eq!(c, 0, "{args:?}: {e}\n{o}");
    serde_json::from_str(&o).unwrap_or_else(|err| panic!("{args:?}: {err}\n{o}"))
}

struct Fx {
    root: PathBuf,
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

impl Fx {
    fn empty(tag: &str) -> Fx {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-sample-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Fx { root }
    }

    /// A copy of `rel` (a directory of the repository).
    fn copy(tag: &str, rel: &str) -> Fx {
        let fx = Fx::empty(tag);
        copy_dir(&repo().join(rel), &fx.root);
        fx
    }

    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
}

/// Every file under `dir`, with its content.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

/// A tuple of the `--json` output as (feature, selected) pairs.
fn tuple(v: &Value) -> Vec<(String, bool)> {
    v.as_array().unwrap().iter().map(|p| (p["feature"].as_str().unwrap().to_string(), p["selected"].as_bool().unwrap())).collect()
}

fn feature(id: &str, name: &str, extra: &str) -> String {
    format!("---\ntype: FeatureDef\nid: {id}\nname: {name}\n{extra}---\n\nThe {name} feature.\n")
}

fn configuration(id: &str, status: &str, features: &[(&str, bool)], extra: &str) -> String {
    let sel: String = features.iter().map(|(f, v)| format!("  {f}: {v}\n")).collect();
    format!("---\ntype: Configuration\nid: {id}\nname: \"Product {id}\"\nstatus: {status}\nfeatureModel: Features\n{extra}features:\n{sel}---\n\nA product.\n")
}

/// A small catalogue: core `Base` (mandatory), dead `Ghost` (excluded by the core `Base`), abstract mandatory `Radio`
/// (an `or` group of `Lora` and `Wifi`), and optional `Camera` and `Logger`.
fn shop() -> Fx {
    let fx = Fx::empty("shop");
    fx.write("_index.md", "---\ntype: Package\nname: Shop\n---\n\nA small product line.\n");
    fx.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nThe catalogue.\n");
    fx.write("Features/Base.md", &feature("FEAT-SH-BASE", "Base", "mandatory: true\nexcludes: [FEAT-SH-GHOST]\n"));
    fx.write("Features/Ghost.md", &feature("FEAT-SH-GHOST", "Ghost", "groupKind: optional\n"));
    fx.write("Features/Radio.md", &feature("FEAT-SH-RADIO", "Radio", "groupKind: or\nisAbstract: true\nmandatory: true\n"));
    fx.write("Features/Radio/Lora.md", &feature("FEAT-SH-LORA", "Lora", ""));
    fx.write("Features/Radio/Wifi.md", &feature("FEAT-SH-WIFI", "Wifi", ""));
    fx.write("Features/Camera.md", &feature("FEAT-SH-CAMERA", "Camera", "groupKind: optional\n"));
    fx.write("Features/Logger.md", &feature("FEAT-SH-LOGGER", "Logger", "groupKind: optional\n"));
    fx.write("Configurations/_index.md", "---\ntype: Package\nname: Configurations\n---\n\nThe products.\n");
    fx.write(
        "Configurations/CONF-SH-ONE.md",
        &configuration("CONF-SH-ONE", "approved", &[("Features::Base", true), ("Features::Radio::Lora", true), ("Features::Camera", true)], ""),
    );
    fx
}

// ── TC-TRS-SAMPLE-001 ────────────────────────────────────────────────────────

#[test]
fn tc_sample_001_the_repository_models_report_the_adr_survey() {
    let gti = json(&repo().join("model_gti"), &["sample", "--json", "--no-slices"]);
    assert_eq!(gti["t"], 2);
    assert_eq!(gti["universe"].as_array().unwrap().len(), 13, "{}", gti["universe"]);
    assert_eq!(gti["validTuples"], 299);
    assert_eq!(gti["coveredTuples"], 238);
    assert_eq!(gti["authored"].as_array().unwrap().iter().filter(|a| a["counted"] == true).count(), 4);
    assert_eq!(gti["uncoveredTuples"].as_array().unwrap().len(), 299 - 238);
    let m = json(&repo().join("model"), &["sample", "--json", "--no-slices"]);
    assert_eq!(m["validTuples"], 132);
    assert_eq!(m["coveredTuples"], 96);
}

#[test]
fn tc_sample_001_core_dead_and_abstract_features_are_outside_the_universe() {
    let fx = shop();
    let v = json(&fx.root, &["sample", "--json", "--no-slices"]);
    let u = strs(&v["universe"]);
    assert_eq!(u, ["Features::Camera", "Features::Logger", "Features::Radio::Lora", "Features::Radio::Wifi"], "{v}");
    // 4 features: 6 pairs × 4 polarities = 24 candidates; only Lora=false ∧ Wifi=false is in no valid product.
    assert_eq!(v["candidateTuples"], 24);
    assert_eq!(v["validTuples"], 23);
    // CONF-SH-ONE = {Camera, Lora}: one value per feature, so one tuple per pair.
    assert_eq!(v["coveredTuples"], 6);
    for key in ["t", "universe", "validTuples", "coveredTuples", "uncoveredTuples"] {
        assert!(v.get(key).is_some(), "{key} missing: {v}");
    }
    // A retired feature leaves the universe.
    fx.write("Features/Logger.md", &feature("FEAT-SH-LOGGER", "Logger", "groupKind: optional\nstatus: retired\n"));
    let v = json(&fx.root, &["sample", "--json", "--no-slices"]);
    assert!(!strs(&v["universe"]).contains(&"Features::Logger".to_string()), "{v}");
}

#[test]
fn tc_sample_001_without_write_nothing_is_written() {
    let fx = shop();
    let before = snapshot(&fx.root);
    let (o, e, c) = run(&fx.root, &["sample"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("Covered by the authored Configurations: 6 of 23"), "{o}");
    assert_eq!(snapshot(&fx.root), before);
}

// ── TC-TRS-SAMPLE-002 ────────────────────────────────────────────────────────

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// A random catalogue of 4–8 features: a forest with random groups, mandatory members, abstract features and
/// cross-tree constraints, plus up to two approved Configurations taken from its valid products. Returns the
/// fixture, its valid products (each the set of selected concrete features) and the authored ones.
fn random_line(seed: u64) -> Option<(Fx, Vec<BTreeSet<String>>, Vec<BTreeSet<String>>, Vec<String>)> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let fx = Fx::empty("rnd");
    fx.write("_index.md", "---\ntype: Package\nname: Line\n---\n\nA random product line.\n");
    fx.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nThe catalogue.\n");
    let n = 4 + rng.below(5);
    let mut parent: Vec<Option<usize>> = Vec::new();
    let mut qname: Vec<String> = Vec::new();
    let mut path: Vec<String> = Vec::new();
    for i in 0..n {
        let p = if i == 0 || rng.below(3) == 0 { None } else { Some(rng.below(i)) };
        parent.push(p);
        let (q, f) = match p {
            None => (format!("Features::F{i}"), format!("Features/F{i}")),
            Some(p) => (format!("{}::F{i}", qname[p]), format!("{}/F{i}", path[p])),
        };
        qname.push(q);
        path.push(f);
    }
    let has_children = |i: usize| parent.iter().any(|p| *p == Some(i));
    let mut is_abstract = vec![false; n];
    for i in 0..n {
        let mut extra = String::new();
        if has_children(i) {
            match rng.below(4) {
                0 => extra.push_str("groupKind: alternative\n"),
                1 => extra.push_str("groupKind: or\n"),
                _ => extra.push_str("groupKind: optional\n"),
            }
            if rng.below(4) == 0 {
                extra.push_str("isAbstract: true\n");
                is_abstract[i] = true;
            }
        } else {
            extra.push_str("groupKind: optional\n");
        }
        if rng.below(5) == 0 {
            extra.push_str("mandatory: true\n");
        }
        if rng.below(6) == 0 {
            let j = rng.below(n);
            if j != i {
                extra.push_str(&format!("requires: [FEAT-RND-F{j:02}]\n"));
            }
        }
        if rng.below(6) == 0 {
            let j = rng.below(n);
            if j != i {
                extra.push_str(&format!("excludes: [FEAT-RND-F{j:02}]\n"));
            }
        }
        fx.write(&format!("{}.md", path[i]), &feature(&format!("FEAT-RND-F{i:02}"), &format!("F{i}"), &extra));
    }
    let concrete: Vec<String> = (0..n).filter(|&i| !is_abstract[i]).map(|i| qname[i].clone()).collect();
    let en = json(&fx.root, &["feature-check", "--enumerate", "--json"]);
    let products: Vec<BTreeSet<String>> = en["variants"].as_array().unwrap().iter().map(|v| strs(v).into_iter().collect()).collect();
    if products.is_empty() {
        return None;
    }
    fx.write("Configurations/_index.md", "---\ntype: Package\nname: Configurations\n---\n\nThe products.\n");
    let mut authored = Vec::new();
    for (k, pick) in [rng.below(products.len()), rng.below(products.len())].into_iter().enumerate().take(1 + rng.below(2)) {
        let p = &products[pick];
        let sel: Vec<(&str, bool)> = concrete.iter().map(|q| (q.as_str(), p.contains(q))).collect();
        fx.write(&format!("Configurations/CONF-RND-{k:03}.md"), &configuration(&format!("CONF-RND-{k:03}"), "approved", &sel, ""));
        authored.push(p.clone());
    }
    Some((fx, products, authored, concrete))
}

/// The t-tuples over `universe` that `product` contains.
fn tuples_of(product: &BTreeSet<String>, universe: &[String], t: usize) -> Vec<Vec<(String, bool)>> {
    fn rec(u: &[String], t: usize, start: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == t {
            out.push(cur.clone());
            return;
        }
        for i in start..u.len() {
            cur.push(i);
            rec(u, t, i + 1, cur, out);
            cur.pop();
        }
    }
    let mut combos = Vec::new();
    rec(universe, t, 0, &mut Vec::new(), &mut combos);
    combos.into_iter().map(|c| c.into_iter().map(|i| (universe[i].clone(), product.contains(&universe[i]))).collect()).collect()
}

#[test]
fn tc_sample_002_proposals_are_valid_and_coverage_matches_a_brute_force_count() {
    let mut checked = 0;
    for seed in 1..=30u64 {
        let Some((fx, products, authored, concrete)) = random_line(seed) else {
            continue;
        };
        // brute force: the universe varies between products; the valid tuples are those some product contains
        let mut universe: Vec<String> = concrete.iter().filter(|q| products.iter().any(|p| p.contains(*q)) && products.iter().any(|p| !p.contains(*q))).cloned().collect();
        universe.sort();
        for t in 1..=3usize {
            let ts = t.to_string();
            let args = ["sample", "--t", ts.as_str(), "--json", "--no-slices"];
            let (o1, e, c) = run(&fx.root, &args);
            assert_eq!(c, 0, "seed {seed} t {t}: {e}");
            let (o2, _, _) = run(&fx.root, &args);
            assert_eq!(o1, o2, "seed {seed} t {t}: two runs with the same seed differ");
            let v: Value = serde_json::from_str(&o1).unwrap();
            assert_eq!(strs(&v["universe"]), universe, "seed {seed} t {t}: {v}");
            let valid: BTreeSet<Vec<(String, bool)>> = products.iter().flat_map(|p| tuples_of(p, &universe, t)).collect();
            let covered: BTreeSet<Vec<(String, bool)>> = authored.iter().flat_map(|p| tuples_of(p, &universe, t)).collect();
            assert_eq!(v["validTuples"].as_u64().unwrap() as usize, valid.len(), "seed {seed} t {t}: {v}");
            assert_eq!(v["coveredTuples"].as_u64().unwrap() as usize, covered.len(), "seed {seed} t {t}: {v}");
            let uncovered: BTreeSet<Vec<(String, bool)>> = v["uncoveredTuples"].as_array().unwrap().iter().map(tuple).collect();
            assert_eq!(uncovered, valid.difference(&covered).cloned().collect(), "seed {seed} t {t}");
            // every proposal is a valid product, and with the authored ones they cover every valid tuple
            let mut all = covered.clone();
            for p in v["proposals"].as_array().unwrap() {
                let sel: BTreeSet<String> = strs(&p["selection"]).into_iter().collect();
                assert!(products.contains(&sel), "seed {seed} t {t}: proposal {sel:?} is not a valid product");
                let new: Vec<_> = tuples_of(&sel, &universe, t).into_iter().filter(|x| all.insert(x.clone())).collect();
                assert_eq!(p["newTuples"].as_u64().unwrap() as usize, new.len(), "seed {seed} t {t}: {p}");
                assert!(!new.is_empty(), "seed {seed} t {t}: a proposal that covers nothing new");
            }
            assert_eq!(all, valid, "seed {seed} t {t}: the proposals leave tuples uncovered");
            assert_eq!(v["coveredAfter"].as_u64().unwrap() as usize, valid.len());
            assert!(v["remainingTuples"].as_array().unwrap().is_empty());
            assert!(v["dropped"].as_array().unwrap().is_empty(), "seed {seed} t {t}: {v}");
        }
        checked += 1;
    }
    assert!(checked >= 20, "only {checked} random models were non-void");
}

#[test]
fn tc_sample_002_written_proposals_validate_and_a_rerun_proposes_nothing() {
    for seed in [3u64, 11, 17] {
        let Some((fx, _, _, _)) = random_line(seed) else { continue };
        let (_, e, c) = run(&fx.root, &["sample", "--write", "Configurations/Sampled", "--no-slices"]);
        assert_eq!(c, 0, "seed {seed}: {e}");
        let (o, e, c) = run(&fx.root, &["validate"]);
        assert_eq!(c, 0, "seed {seed}: {e}\n{o}");
        let v = json(&fx.root, &["sample", "--json", "--no-slices"]);
        assert!(v["proposals"].as_array().unwrap().is_empty(), "seed {seed}: {v}");
        assert_eq!(v["coveredTuples"], v["validTuples"]);
    }
}

#[test]
fn tc_sample_002_another_seed_still_completes_the_coverage() {
    let m = repo().join("examples/ple-fixture/model");
    let a = json(&m, &["sample", "--json", "--no-slices"]);
    let b = json(&m, &["sample", "--json", "--no-slices", "--seed", "42"]);
    for v in [&a, &b] {
        assert_eq!(v["coveredAfter"], v["validTuples"], "{v}");
        assert!(v["proposals"].as_array().unwrap().len() <= 10, "{v}");
    }
    assert_eq!(a["seed"], 0);
    assert_eq!(b["seed"], 42);
}

// ── TC-TRS-SAMPLE-003 ────────────────────────────────────────────────────────

#[test]
fn tc_sample_003_write_on_model_gti() {
    let fx = Fx::copy("gti", "model_gti");
    let proposed = json(&fx.root, &["sample", "--json", "--no-slices"]);
    let (o, e, c) = run(&fx.root, &["sample", "--write", "Configurations/Sampled"]);
    assert_eq!(c, 0, "{e}\n{o}");
    let dir = fx.path("Configurations/Sampled");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    assert!(!files.is_empty() && files.len() <= 5, "{files:?}");
    let first = std::fs::read_to_string(&files[0]).unwrap();
    for want in ["type: Configuration", "id: CONF-SAMPLE-001", "status: draft", "featureModel: Features", "- sampled", "t = 2, seed 0", "syscribe sample --write Configurations/Sampled", "syscribe 0."] {
        assert!(first.contains(want), "{want} missing:\n{first}");
    }
    let (o, e, c) = run(&fx.root, &["validate"]);
    assert_eq!(c, 0, "{e}\n{o}");
    // each written file's effective selection is the proposal's
    for p in proposed["proposals"].as_array().unwrap() {
        let id = p["id"].as_str().unwrap();
        let conf = json(&fx.root, &["configure", id, "--json"]);
        let on: BTreeSet<String> = conf["provenance"]["selections"].as_array().unwrap().iter().filter(|s| s["selected"] == true).map(|s| s["feature"].as_str().unwrap().to_string()).collect();
        let want: BTreeSet<String> = strs(&p["selection"]).into_iter().collect();
        assert_eq!(on, want, "{id}: {conf}");
        assert_eq!(conf["satisfiable"], true);
    }
    let after = json(&fx.root, &["sample", "--json", "--no-slices"]);
    assert_eq!(after["coveredTuples"], 299, "{after}");
    assert!(after["proposals"].as_array().unwrap().is_empty());
}

#[test]
fn tc_sample_003_a_directory_outside_the_model_is_refused() {
    let fx = shop();
    let before = snapshot(&fx.root);
    let outside = std::env::temp_dir().join(format!("syscribe-sample-outside-{}", std::process::id()));
    let (_, e, c) = run(&fx.root, &["sample", "--write", outside.to_str().unwrap()]);
    assert_eq!(c, 1, "{e}");
    assert!(e.contains("outside the model root"), "{e}");
    assert!(!outside.exists());
    let (_, e, c) = run(&fx.root, &["sample", "--write", "../escape"]);
    assert_eq!(c, 1, "{e}");
    assert_eq!(snapshot(&fx.root), before);
    // an absolute path inside the model is accepted
    let inside = fx.path("Configurations/Sampled");
    let (_, e, c) = run(&fx.root, &["sample", "--write", inside.to_str().unwrap(), "--id-prefix", "CONF-SH-SAMPLE"]);
    assert_eq!(c, 0, "{e}");
    assert!(inside.join("CONF-SH-SAMPLE-001.md").exists());
}

#[test]
fn tc_sample_003_evidence_transfer_notice() {
    let fx = Fx::copy("et", "examples/evidence-transfer");
    let m = fx.path("model");
    fx.write("model/Features/Logo.md", &feature("FEAT-ET-LOGO", "Logo", "groupKind: optional\n"));
    let (_, e, c) = run(&m, &["sample", "--write", "Configurations/Sampled"]);
    assert_eq!(c, 0, "{e}");
    assert_eq!(e.matches("notice: [results] transfer is on").count(), 1, "{e}");
}

// ── TC-TRS-SAMPLE-004 ────────────────────────────────────────────────────────

fn param_line(constraint: Option<&str>) -> Fx {
    let fx = Fx::empty("param");
    let pc = constraint.map(|x| format!("parameterConstraints:\n  - id: PC-P-MIN\n    expression: \"{x}\"\n    appliesWhen: Features::Pump\n")).unwrap_or_default();
    fx.write("_index.md", "---\ntype: Package\nname: Line\n---\n\nA line.\n");
    fx.write("Features/_index.md", &format!("---\ntype: Package\nname: Features\n{pc}---\n\nThe catalogue.\n"));
    fx.write(
        "Features/Pump.md",
        &feature("FEAT-PP-PUMP", "Pump", "groupKind: optional\nparameters:\n  - name: p\n    type: ScalarValues::Integer\n    range: \"10..20\"\n    isRequired: true\n  - name: q\n    type: ScalarValues::Integer\n    range: \"1..5\"\n    default: 3\n    isRequired: true\n"),
    );
    fx.write("Features/Fan.md", &feature("FEAT-PP-FAN", "Fan", "groupKind: optional\n"));
    fx
}

fn bindings_of(v: &Value) -> Vec<Value> {
    v["proposals"].as_array().unwrap().iter().filter(|p| strs(&p["selection"]).contains(&"Features::Pump".to_string())).map(|p| p["parameterBindings"].clone()).collect()
}

#[test]
fn tc_sample_004_required_parameters_take_a_bound_that_satisfies_the_constraints() {
    // no constraint: the lower bound, and the parameter with a default is left alone
    let fx = param_line(None);
    let v = json(&fx.root, &["sample", "--json", "--no-slices"]);
    let b = bindings_of(&v);
    assert!(!b.is_empty(), "{v}");
    for x in &b {
        assert_eq!(x, &serde_json::json!({"Features::Pump.p": 10}), "{v}");
    }
    // p >= 15 breaks the lower bound: the upper one
    let fx = param_line(Some("Features::Pump.p >= 15"));
    let v = json(&fx.root, &["sample", "--json", "--no-slices"]);
    for x in bindings_of(&v) {
        assert_eq!(x, serde_json::json!({"Features::Pump.p": 20}), "{v}");
    }
    let (_, e, c) = run(&fx.root, &["sample", "--write", "Configurations/Sampled"]);
    assert_eq!(c, 0, "{e}");
    let (o, e, c) = run(&fx.root, &["validate"]);
    assert_eq!(c, 0, "{e}\n{o}");
    // no value in the range satisfies p >= 25: dropped, naming the constraint, exit 0
    let fx = param_line(Some("Features::Pump.p >= 25"));
    let (o, e, c) = run(&fx.root, &["sample", "--json", "--no-slices"]);
    assert_eq!(c, 0, "{e}");
    let v: Value = serde_json::from_str(&o).unwrap();
    let dropped = v["dropped"].as_array().unwrap();
    assert!(!dropped.is_empty(), "{v}");
    assert!(dropped.iter().all(|d| strs(&d["constraints"]) == ["PC-P-MIN"]), "{v}");
    assert!(bindings_of(&v).is_empty(), "{v}");
    assert!(v["remainingTuples"].as_array().unwrap().iter().any(|t| tuple(t).contains(&("Features::Pump".to_string(), true))), "{v}");
}

#[test]
fn tc_sample_004_an_equality_constraint_takes_its_constant() {
    let fx = param_line(Some("Features::Pump.p == 13"));
    let v = json(&fx.root, &["sample", "--json", "--no-slices"]);
    for x in bindings_of(&v) {
        assert_eq!(x, serde_json::json!({"Features::Pump.p": 13}), "{v}");
    }
    assert!(v["dropped"].as_array().unwrap().is_empty(), "{v}");
}

// ── TC-TRS-SAMPLE-005 ────────────────────────────────────────────────────────

#[test]
fn tc_sample_005_a_staged_base_is_completed_by_children() {
    let fx = Fx::copy("plf", "examples/ple-fixture");
    let m = fx.path("model");
    let v = json(&m, &["sample", "--base", "CONF-PLF-BUILD-001", "--json", "--no-slices"]);
    assert_eq!(v["base"], "CONF-PLF-BUILD-001");
    let decided = ["Features::Platform::CortexM", "Features::Link::Lora", "Features::Propulsion", "Features::Platform::RiscV"];
    let universe = strs(&v["universe"]);
    assert!(universe.contains(&"Features::Camera".to_string()) && universe.contains(&"Features::Logging".to_string()), "{v}");
    for d in decided {
        assert!(!universe.contains(&d.to_string()), "{d} is decided by the base: {v}");
    }
    let proposals = v["proposals"].as_array().unwrap();
    assert!(!proposals.is_empty(), "{v}");
    for p in proposals {
        for d in decided {
            assert!(p["features"].get(d).is_none(), "{p}");
        }
    }
    assert_eq!(v["coveredAfter"], v["validTuples"]);
    let (_, e, c) = run(&m, &["sample", "--base", "CONF-PLF-BUILD-001", "--write", "Configurations/Sampled"]);
    assert_eq!(c, 0, "{e}");
    let text = std::fs::read_to_string(m.join("Configurations/Sampled/CONF-SAMPLE-001.md")).unwrap();
    assert!(text.contains("derivedFrom: CONF-PLF-BUILD-001"), "{text}");
    let (o, e, _) = run(&m, &["validate", "--json"]);
    let r: Value = serde_json::from_str(&o).unwrap_or_else(|_| panic!("{e}\n{o}"));
    let ours: Vec<&Value> = r.as_array().unwrap().iter().filter(|f| f["file"].as_str().unwrap_or("").contains("Sampled")).collect();
    assert!(ours.iter().all(|f| f["severity"] != "error"), "{ours:?}");
    assert!(!ours.iter().any(|f| f["code"] == "E754"), "{ours:?}");
    // the children count as covering: nothing left to propose
    let v = json(&m, &["sample", "--base", "CONF-PLF-BUILD-001", "--json", "--no-slices"]);
    assert!(v["proposals"].as_array().unwrap().is_empty(), "{v}");
}

#[test]
fn tc_sample_005_a_base_must_be_approved_or_released() {
    let m = repo().join("examples/ple-fixture/model");
    let (_, e, c) = run(&m, &["sample", "--base", "CONF-PLF-FLIGHT-001"]);
    assert_eq!(c, 1, "{e}");
    assert!(e.contains("E215") && e.contains("draft"), "{e}");
    let (_, e, c) = run(&m, &["sample", "--base", "CONF-NOPE"]);
    assert_eq!(c, 1, "{e}");
}

#[test]
fn tc_sample_005_cross_tier_constraints_need_a_base() {
    let vehicle = repo().join("examples/hple-multitier/vehicle/model");
    let (o, e, c) = run(&vehicle, &["sample"]);
    assert_eq!(c, 1, "{e}");
    assert!(o.is_empty(), "{o}");
    assert!(e.contains("'Features::Towing' requires 'FEAT-PACK-ACTIVE-COOLING'") && e.contains("--base"), "{e}");
    let (_, e, c) = run(&vehicle, &["sample", "--base", "CONF-VEHICLE-STD-001"]);
    assert_eq!(c, 0, "{e}");
}

#[test]
fn tc_sample_005_lower_tier_selections_are_fixed_facts() {
    let fx = Fx::copy("hple", "examples/hple-multitier");
    let m = fx.path("vehicle/model");
    // Roof varies freely; Silent excludes the pack's active cooling, which the consolidated pack selects.
    fx.write("vehicle/model/Features/Roof.md", &feature("FEAT-VEHICLE-ROOF", "Roof", "groupKind: optional\n"));
    fx.write("vehicle/model/Features/Silent.md", &feature("FEAT-VEHICLE-SILENT", "Silent", "groupKind: optional\nexcludes: [FEAT-PACK-ACTIVE-COOLING]\n"));
    fx.write(
        "vehicle/model/Configurations/CONF-VEHICLE-BASE-001.md",
        &configuration(
            "CONF-VEHICLE-BASE-001",
            "approved",
            &[("Features", true)],
            "subConfigurations: CONF-PACK-STD-001\nparameterBindings:\n  Features::Pack.packCapacityKwh: 75.0\n  Features::Cell.manufacturingSiteCode: US\n",
        ),
    );
    let v = json(&m, &["sample", "--base", "CONF-VEHICLE-BASE-001", "--json", "--no-slices"]);
    assert_eq!(strs(&v["universe"]), ["Features::Roof", "Features::Towing"], "{v}");
    let proposals = v["proposals"].as_array().unwrap();
    assert!(!proposals.is_empty(), "{v}");
    for p in proposals {
        assert_eq!(p["features"]["Features::Silent"], false, "{p}");
    }
    let (_, e, c) = run(&m, &["sample", "--base", "CONF-VEHICLE-BASE-001", "--write", "Configurations/Sampled"]);
    assert_eq!(c, 0, "{e}");
    let text = std::fs::read_to_string(m.join("Configurations/Sampled/CONF-SAMPLE-001.md")).unwrap();
    assert!(text.contains("subConfigurations:\n- CONF-PACK-STD-001"), "{text}");
    let (o, e, _) = run(&m, &["validate", "--json"]);
    let r: Value = serde_json::from_str(&o).unwrap_or_else(|_| panic!("{e}\n{o}"));
    let errs: Vec<&Value> = r.as_array().unwrap().iter().filter(|f| f["severity"] == "error").collect();
    assert!(errs.is_empty(), "{errs:?}");
}

// ── TC-TRS-SAMPLE-006 ────────────────────────────────────────────────────────

#[test]
fn tc_sample_006_t_is_one_to_three() {
    let fx = shop();
    for bad in ["4", "0", "x"] {
        let (_, e, c) = run(&fx.root, &["sample", "--t", bad]);
        assert_eq!(c, 1, "--t {bad}: {e}");
        assert!(e.contains("--t"), "{e}");
    }
    let (_, e, c) = run(&fx.root, &["sample", "--frobnicate"]);
    assert_eq!(c, 1, "{e}");
}

#[test]
fn tc_sample_006_too_many_candidate_tuples_are_refused() {
    let fx = Fx::empty("big");
    fx.write("_index.md", "---\ntype: Package\nname: Big\n---\n\nMany features.\n");
    fx.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nThe catalogue.\n");
    for i in 0..500 {
        fx.write(&format!("Features/F{i:03}.md"), &feature(&format!("FEAT-BIG-F{i:03}"), &format!("F{i:03}"), "groupKind: optional\n"));
    }
    let (o, e, c) = run(&fx.root, &["sample", "--t", "3"]);
    assert_eq!(c, 1, "{e}\n{o}");
    // C(500, 3) · 2^3
    assert!(e.contains("500 features") && e.contains("165668000") && e.contains("--t 2"), "{e}");
}

#[test]
fn tc_sample_006_max_configs_stops_and_lists_what_is_left() {
    let v = json(&repo().join("model_gti"), &["sample", "--max-configs", "1", "--json", "--no-slices"]);
    assert_eq!(v["proposals"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["stoppedByMaxConfigs"], true);
    let left = v["remainingTuples"].as_array().unwrap().len();
    assert!(left > 0, "{v}");
    assert_eq!(v["coveredAfter"].as_u64().unwrap() as usize + left, 299);
    let (o, e, c) = run(&repo().join("model_gti"), &["sample", "--max-configs", "1"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("--max-configs stopped the generation") && o.contains("Uncovered 2-tuples"), "{o}");
}

#[test]
fn tc_sample_006_new_slices() {
    let fx = Fx::copy("slices", "examples/evidence-transfer");
    let m = fx.path("model");
    // Logo gates no element: a product that differs from an authored one only in Logo changes no test's slice.
    fx.write("model/Features/Logo.md", &feature("FEAT-ET-LOGO", "Logo", "groupKind: optional\n"));
    let before = snapshot(&fx.root);
    let v = json(&m, &["sample", "--json"]);
    let proposals = v["proposals"].as_array().unwrap();
    assert!(!proposals.is_empty(), "{v}");
    for p in proposals {
        assert_eq!(p["newSlices"], 0, "{p}");
    }
    let (o, _, _) = run(&m, &["sample"]);
    assert!(o.contains("observed by no test"), "{o}");
    let v = json(&m, &["sample", "--json", "--no-slices"]);
    assert!(v["proposals"].as_array().unwrap().iter().all(|p| p.get("newSlices").is_none()), "{v}");
    assert_eq!(snapshot(&fx.root), before, "computing slices wrote something");
    // a feature that gates a test does change it
    let v = json(&repo().join("examples/ple-fixture/model"), &["sample", "--json"]);
    assert!(v["proposals"].as_array().unwrap().iter().any(|p| p["newSlices"].as_u64().unwrap_or(0) > 0), "{v}");
}

// ── TC-TRS-SAMPLE-007 ────────────────────────────────────────────────────────

fn w255(model: &Path) -> Vec<Value> {
    let (o, e, _) = run(model, &["validate", "--json"]);
    let r: Value = serde_json::from_str(&o).unwrap_or_else(|_| panic!("{e}\n{o}"));
    r.as_array().unwrap().iter().filter(|f| f["code"] == "W255").cloned().collect()
}

#[test]
fn tc_sample_007_the_interaction_coverage_gate() {
    let fx = shop();
    assert!(w255(&fx.root).is_empty(), "off by default");
    fx.write(".syscribe.toml", "[variability]\ninteraction_coverage = 2\n");
    let w = w255(&fx.root);
    assert_eq!(w.len(), 1, "{w:?}");
    let msg = w[0]["message"].as_str().unwrap();
    assert!(msg.contains("cover 6 of 23 valid 2-tuples") && msg.contains("17 uncovered") && msg.contains("sample --t 2"), "{msg}");
    let (_, _, c) = run(&fx.root, &["validate", "--deny", "W255"]);
    assert_ne!(c, 0);
    // draft proposals do not satisfy it; promoted ones do
    let (_, e, c) = run(&fx.root, &["sample", "--write", "Configurations/Sampled"]);
    assert_eq!(c, 0, "{e}");
    assert_eq!(w255(&fx.root).len(), 1);
    for f in std::fs::read_dir(fx.path("Configurations/Sampled")).unwrap() {
        let p = f.unwrap().path();
        let t = std::fs::read_to_string(&p).unwrap().replace("status: draft", "status: approved");
        std::fs::write(&p, t).unwrap();
    }
    assert!(w255(&fx.root).is_empty());
    let (_, _, c) = run(&fx.root, &["validate", "--deny", "W255"]);
    assert_eq!(c, 0);
    // t = 1 and a malformed value
    fx.write(".syscribe.toml", "[variability]\ninteraction_coverage = 4\n");
    let (o, _, _) = run(&fx.root, &["validate", "--json"]);
    assert!(o.contains("W757") && o.contains("interaction_coverage"), "{o}");
}
