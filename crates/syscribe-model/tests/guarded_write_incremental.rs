//! The guarded write revalidated incrementally (GH #583, `ADR-SYS-LSP-006`): `TC-TRS-MCP-051`, the
//! property test (for random writes, [`guarded_write_live`] decides exactly as the reference
//! [`guarded_write_cached`] and leaves the model a walk would read) and the 10,000-element benchmark (ignored;
//! run in release).

mod synth;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::graph::build_graph;
use syscribe_model::mutate::{compute_baseline, guarded_write_cached, guarded_write_live, Baseline, GuardedWriteOutcome, LiveModel};
use syscribe_model::resolver::Resolver;
use syscribe_model::stage_timer::{mark, record};
use syscribe_model::walker::walk_model;

use synth::edits::{copy_dir, random_overlay, Rng, Vocab};

type Inspect<'a> = Option<&'a dyn Fn(&[RawElement]) -> usize>;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

// ---- Writes ----------------------------------------------------------------------------------------------

/// One file of a write: its model-root-relative path and new text (`None`: removed).
type Write = Vec<(String, Option<String>)>;

/// One random write: the #429 edits (a reference retargeted, added or removed, an id, status, name or type
/// changed, the YAML broken, an element emptied, a feature flipped, a sheet row added or removed, a new file,
/// two files at once), plus what a write tool does and an editor does not: remove a file, create one in a new
/// package directory, and change a file that is not a model document.
fn random_write(rng: &mut Rng, vocab: &Vocab, root: &Path, n: usize) -> (String, Write) {
    let rel = |p: &Path| p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
    match rng.below(12) {
        0 => {
            let p = rng.pick(&vocab.files).clone();
            (format!("remove {}", rel(&p)), vec![(rel(&p), None)])
        }
        1 => {
            let dir = rel(rng.pick(&vocab.dirs));
            let pkg = if dir.is_empty() { format!("NewPkg{n}") } else { format!("{dir}/NewPkg{n}") };
            let t = vocab.target(rng);
            let mut w: Write = vec![(
                format!("{pkg}/NewPart{n}.md"),
                Some(format!("---\ntype: PartDef\nname: NewPart{n}\nsatisfies: [{t}]\n---\n\nNew part.\n")),
            )];
            if rng.below(2) == 0 {
                w.push((format!("{pkg}/_index.md"), Some(format!("---\ntype: Package\nname: NewPkg{n}\n---\n\nA new package.\n"))));
            }
            (format!("new package {pkg} naming {t}"), w)
        }
        2 => {
            let (what, file) = match rng.below(3) {
                0 => ("a note beside the model", "notes.txt"),
                1 => ("an empty .syscribe.toml", ".syscribe.toml"),
                _ => ("an SVG", "Extra.svg"),
            };
            let text = if file == ".syscribe.toml" && root.join(file).exists() { None } else { Some("x\n".to_string()) };
            (format!("write {what}"), vec![(file.to_string(), text)])
        }
        _ => {
            let (what, dirty) = random_overlay(rng, vocab, n);
            (what.join("; "), dirty.into_iter().map(|(p, t)| (rel(&p), Some(t))).collect())
        }
    }
}

fn apply_write(write: Write) -> impl Fn(&Path) -> Result<(), String> {
    move |root: &Path| {
        for (rel, text) in &write {
            let p = root.join(rel);
            match text {
                Some(t) => {
                    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
                    std::fs::write(&p, t).map_err(|e| e.to_string())?;
                }
                None => std::fs::remove_file(&p).map_err(|e| e.to_string())?,
            }
        }
        Ok(())
    }
}

/// Snapshot the files `write` touches, to put the model back after a committed write.
fn snapshot(root: &Path, write: &Write) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    write.iter().map(|(rel, _)| (root.join(rel), std::fs::read(root.join(rel)).ok())).collect()
}

fn restore(snap: &[(PathBuf, Option<Vec<u8>>)]) {
    for (p, b) in snap {
        match b {
            Some(b) => std::fs::write(p, b).unwrap(),
            None => {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    // Directories the write created are left empty: they hold no model file.
}

/// An outcome as compared: written, reason, the four deltas as sorted multisets, and the diff.
fn outcome_key(o: &GuardedWriteOutcome) -> (bool, Option<String>, [Vec<(String, String, String)>; 4], String) {
    let s = |v: &[(String, String, String)]| {
        let mut v = v.to_vec();
        v.sort();
        v
    };
    (o.written, o.reason.clone(), [s(&o.new_errors), s(&o.resolved_errors), s(&o.new_warnings), s(&o.resolved_warnings)], o.diff.clone())
}

/// The elements as compared with a walk: every field, order included.
fn model_key(elements: &[RawElement]) -> serde_json::Value {
    serde_json::to_value(elements).unwrap()
}

/// Where two models first differ, for the failure message.
fn first_difference(a: &[RawElement], b: &[RawElement]) -> String {
    let n = a.iter().zip(b).position(|(x, y)| serde_json::to_value(x).unwrap() != serde_json::to_value(y).unwrap());
    match n {
        Some(i) => format!(
            "element {i}: {} ({}) vs {} ({})\n{}\n{}",
            a[i].qualified_name,
            a[i].file_path,
            b[i].qualified_name,
            b[i].file_path,
            serde_json::to_string(&a[i]).unwrap(),
            serde_json::to_string(&b[i]).unwrap()
        ),
        None => format!("lengths {} vs {}", a.len(), b.len()),
    }
}

/// Run `cases` random writes over a copy of the model at `src`. Each write goes through the reference path and
/// through the incremental one, as a dry run and as a commit (the model put back in between); the outcomes and
/// the candidate baselines must be equal, and the model the incremental path leaves must equal a walk of the
/// model as the write left it. Returns (cases, how many were spliced).
fn property(tag: &str, src: &Path, cases: usize, seed: u64) -> (usize, usize) {
    let dir = synth::temp_root(&format!("gw-prop-{tag}"));
    let root = dir.join("model");
    copy_dir(src, &root);
    let root = root.canonicalize().unwrap();
    let base = walk_model(&root).unwrap();
    syscribe_model::overlay::install_guard(&root, &base);
    let config = ValidateConfig::with_model_root(&root);
    let baseline: Baseline = compute_baseline(&root, &base, &config);
    let base_key = model_key(&base);
    let vocab = Vocab::of(&root, &base);
    let mut rng = Rng(seed);
    let mut spliced = 0;
    let mut reloads = 0;
    // `inspect` sees the candidate; its answer (the element count) must agree too.
    let count = |e: &[RawElement]| e.len();
    for n in 0..cases {
        let (what, write) = random_write(&mut rng, &vocab, &root, n);
        let ctx = format!("{tag} case {n} (seed {seed:#x}): {what}");
        for dry_run in [true, false] {
            let snap = snapshot(&root, &write);
            let (reference, ref_inspected, ref_candidate) =
                guarded_write_cached(&root, &baseline, &config, dry_run, true, false, apply_write(write.clone()), Some(&count as &dyn Fn(&[RawElement]) -> usize), |_| true);
            let walked_after = walk_model(&root).unwrap();
            restore(&snap);
            let mut live = base.clone();
            let got = guarded_write_live(&root, &mut live, usize::MAX, &baseline, &config, dry_run, true, false, apply_write(write.clone()), Some(&count as &dyn Fn(&[RawElement]) -> usize), |_| true);
            assert_eq!(outcome_key(&got.outcome), outcome_key(&reference), "{ctx} (dry run {dry_run}): outcome");
            assert_eq!(got.inspected, ref_inspected, "{ctx}: inspected");
            assert_eq!(got.candidate, ref_candidate, "{ctx}: the committed findings");
            spliced += usize::from(got.incremental && !dry_run);
            match got.live {
                LiveModel::Unchanged => assert!(model_key(&live) == base_key, "{ctx}: the model was not put back as it was: {}", first_difference(&live, &base)),
                LiveModel::Committed => {
                    assert!(got.outcome.written);
                    assert!(model_key(&live) == model_key(&walked_after), "{ctx}: the committed model differs from a walk: {}", first_difference(&live, &walked_after))
                }
                // Splicing back may need the walk (a sheet regaining rows): the store reads the model again.
                LiveModel::Reload => reloads += 1,
            }
            restore(&snap);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("{tag}: {cases} writes, {spliced} commits spliced, {reloads} runs left the model to be read again");
    (cases, spliced)
}

/// TC-TRS-MCP-051: for random writes over the LSP test fixture, the example models (a single-file
/// feature model, imported requirements with overlays and read-only base files, the product-line fixture) and
/// synthetic models, the incremental guarded write gives the reference path's outcome (written or refused,
/// the reason, the error and warning deltas, the diff, the inspected candidate, the committed findings), puts
/// the model back exactly after a dry run or refusal, and after a commit holds exactly what a walk reads. One
/// test, because a model's `[ids.prefixes]` and model guards are process-wide. `SYSCRIBE_GW_CASES` /
/// `SYSCRIBE_GW_SEED` widen or vary the run.
#[test]
fn incremental_guarded_writes_equal_the_reference() {
    let cases: usize = std::env::var("SYSCRIBE_GW_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(24);
    let seed: u64 = std::env::var("SYSCRIBE_GW_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0x5eed_0583);
    let mut runs = Vec::new();
    runs.push(property("fixture", &repo().join("crates/syscribe/tests/fixtures/model"), cases, seed));
    runs.push(property("single-file-fm", &repo().join("examples/single-file-feature-model/model"), cases / 2, seed ^ 1));
    runs.push(property("reqif-overlay", &repo().join("examples/reqif-overlay/model"), cases / 2, seed ^ 2));
    runs.push(property("ple-fixture", &repo().join("examples/ple-fixture/model"), cases / 2, seed ^ 3));
    let src = synth::temp_root("gw-prop-src");
    synth::product_line(&src.join("pl"), 300);
    runs.push(property("product-line", &src.join("pl"), cases, seed ^ 4));
    synth::flat(&src.join("flat"), 150);
    runs.push(property("flat", &src.join("flat"), cases / 2, seed ^ 5));
    let _ = std::fs::remove_dir_all(&src);
    syscribe_model::fsio::set_model_guard(Path::new("/"), None);
    let (total, spliced): (usize, usize) = runs.iter().fold((0, 0), |(a, b), (c, d)| (a + c, b + d));
    eprintln!("{total} writes, {spliced} commits spliced");
    assert!(spliced * 2 >= total, "most writes should splice: {spliced} of {total}");
}

// ---- Benchmark --------------------------------------------------------------------------------------------

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn print_stages(what: &str, total: Duration, stages: &[(&'static str, Duration)]) {
    eprintln!("   {what}: {:.1} ms", ms(total));
    for (label, d) in stages {
        if ms(*d) >= 0.5 {
            eprintln!("       {label:<32} {:7.1} ms", ms(*d));
        }
    }
}

/// The store's reload after a commit: walk, configuration, graph, resolver.
fn reload(root: &Path) -> Vec<RawElement> {
    let elements = walk_model(root).unwrap();
    mark("reload: walk");
    rebuild(root, &elements);
    elements
}

/// What a store derives from the elements: configuration, graph, resolver.
fn rebuild(root: &Path, elements: &[RawElement]) {
    let config = ValidateConfig::with_model_root(root);
    mark("rebuild: config");
    std::hint::black_box(build_graph(elements));
    mark("rebuild: graph");
    std::hint::black_box((Resolver::new(elements), config));
    mark("rebuild: resolver");
}

fn update_status(rel: String, to: &'static str) -> impl Fn(&Path) -> Result<(), String> {
    move |root: &Path| {
        let p = root.join(&rel);
        let text = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
        let fields = serde_json::json!({ "status": to });
        let out = syscribe_model::mutate::apply_update_fields(&text, Some(&fields), None).map_err(|e| e.to_string())?;
        std::fs::write(&p, out).map_err(|e| e.to_string())
    }
}

fn create(rel: String, text: String) -> impl Fn(&Path) -> Result<(), String> {
    move |root: &Path| syscribe_model::mutate::write_confined(root, &rel, &text).map_err(|e| e.to_string())
}

/// `TC-TRS-MCP-051`'s measurement: the guarded write (dry run and commit) of a status update and of a new
/// element on the 10,000-element product line and flat models, by stage: the reference path followed by the
/// store's reload, then the incremental path followed by what a store rebuilds from the elements it keeps.
#[test]
#[ignore = "builds 10,000-element models; run with `cargo test --release -p syscribe-model --test guarded_write_incremental -- --ignored --nocapture`"]
fn benchmark_guarded_write_on_10k_elements() {
    for (tag, gen) in [("product-line", synth::product_line as fn(&Path, usize)), ("flat", synth::flat)] {
        let dir = synth::temp_root(&format!("gw-bench-{tag}"));
        gen(&dir.join("model"), 10_000);
        let root: PathBuf = dir.join("model").canonicalize().unwrap();
        let mut elements = walk_model(&root).unwrap();
        let config = ValidateConfig::with_model_root(&root);
        let t = Instant::now();
        let mut baseline: Baseline = compute_baseline(&root, &elements, &config);
        eprintln!("== {tag}: {} elements | baseline {:.1} ms", elements.len(), ms(t.elapsed()));
        let req = match tag {
            "product-line" => format!("Pkg000/Requirements/{}.md", synth::req_id(0, 10)),
            _ => "Pkg000/REQ-SYN-00000.md".to_string(),
        };
        let new_text = |n: u32| format!("---\ntype: Requirement\nid: REQ-SYN-99999{n}\nname: \"N\"\nstatus: draft\nreqDomain: software\n---\n\nThe system shall n.\n");
        for incremental in [false, true] {
            eprintln!(" -- {} path", if incremental { "incremental" } else { "reference" });
            let n = u32::from(incremental);
            let cases: Vec<(&str, Box<dyn Fn(&Path) -> Result<(), String>>)> = vec![
                ("update status", Box::new(update_status(req.clone(), if incremental { "approved" } else { "review" }))),
                ("create element", Box::new(create(format!("Pkg000/REQ-SYN-99999{n}.md"), new_text(n)))),
            ];
            for (what, apply) in &cases {
                for dry in [true, false] {
                    let label = format!("{what} ({})", if dry { "dry run" } else { "commit" });
                    let t = Instant::now();
                    if incremental {
                        let (got, stages) = record(|| {
                            let got = guarded_write_live(&root, &mut elements, usize::MAX, &baseline, &config, dry, true, false, apply, None as Inspect, |_| true);
                            if got.live != LiveModel::Reload {
                                rebuild(&root, &elements);
                            }
                            got
                        });
                        let total = t.elapsed();
                        assert!(got.outcome.reason.is_none(), "{what}: {:?}", got.outcome.reason);
                        assert!(got.incremental, "{what}: not spliced");
                        print_stages(&format!("{label}, the store rebuilt"), total, &stages);
                        if !dry {
                            baseline = got.candidate.expect("committed");
                        }
                    } else {
                        let ((out, _, cand), stages) = record(|| guarded_write_cached(&root, &baseline, &config, dry, true, false, apply, None as Inspect, |_| true));
                        let total = t.elapsed();
                        assert!(out.reason.is_none(), "{what}: {:?}", out.reason);
                        print_stages(&label, total, &stages);
                        if !dry {
                            baseline = cand.expect("committed");
                            let t = Instant::now();
                            let (e, stages) = record(|| reload(&root));
                            elements = e;
                            print_stages("reload after the commit", t.elapsed(), &stages);
                        }
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
