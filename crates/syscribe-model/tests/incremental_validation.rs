//! Incremental revalidation (GH #429): `TC-TRS-LSP-054` (the property test: for random edits,
//! the incremental findings equal a full validation's) and `TC-TRS-LSP-055` (the 10,000-element
//! benchmark, ignored; run in release).

mod synth;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use syscribe_model::config::ValidateConfig;
use syscribe_model::incremental::Revalidator;
use syscribe_model::projection::{self, SelectionOutcome};
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::{validate_with_config, Finding};
use syscribe_model::walker::walk_model;

use synth::edits::{copy_dir, random_overlay, Rng, Vocab};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A sortable key of a finding list: incremental and full findings are compared as multisets.
fn key(fs: &[Finding]) -> Vec<(String, String, String, String)> {
    let mut v: Vec<_> = fs.iter().map(|f| (f.code.to_string(), f.file.clone(), f.message.clone(), format!("{:?}", f.severity))).collect();
    v.sort();
    v
}

/// The findings of the model with `dirty` saved: written, walked from disk, validated, reverted.
fn saved_findings(root: &Path, dirty: &[(PathBuf, String)], lens: Option<&str>) -> Vec<Finding> {
    let before: Vec<Option<String>> = dirty.iter().map(|(p, _)| std::fs::read_to_string(p).ok()).collect();
    for (p, t) in dirty {
        std::fs::write(p, t).unwrap();
    }
    let elements = walk_model(root).unwrap();
    let config = ValidateConfig::with_model_root(root);
    let out = match lens.map(|l| projection::resolve_config_flag(&elements, l)) {
        Some(SelectionOutcome::Resolved(sel)) => projection::validate_projected(&elements, &config, &sel),
        _ => validate_with_config(&elements, &config).findings,
    };
    for ((p, _), b) in dirty.iter().zip(before) {
        match b {
            Some(t) => std::fs::write(p, t).unwrap(),
            None => std::fs::remove_file(p).unwrap(),
        }
    }
    out
}

/// Run `cases` random overlays over a copy of the model at `src`, comparing the incremental
/// findings with a full validation of the saved edit; with `lens`, the projected findings too.
fn property(tag: &str, src: &Path, cases: usize, seed: u64, lens: Option<&str>) -> usize {
    let dir = synth::temp_root(&format!("prop-{tag}"));
    let root = dir.join("model");
    copy_dir(src, &root);
    let root = root.canonicalize().unwrap();
    let base = walk_model(&root).unwrap();
    let config = ValidateConfig::with_model_root(&root);
    let rv = Revalidator::new(&root, &base);
    let vocab = Vocab::of(&root, &base);
    let mut rng = Rng(seed);
    assert_eq!(key(&rv.findings(&base, &config, &[])), key(&saved_findings(&root, &[], None)), "{tag}: no overlay");
    let mut checked = 0;
    for n in 0..cases {
        let (what, dirty) = random_overlay(&mut rng, &vocab, n);
        let incremental = rv.findings(&base, &config, &dirty);
        let full = saved_findings(&root, &dirty, None);
        assert_eq!(key(&incremental), key(&full), "{tag} case {n} (seed {seed}): {what:?}");
        // Asked again (another document's publish): the memo answers, unchanged.
        assert_eq!(key(&rv.findings(&base, &config, &dirty)), key(&full), "{tag} case {n}: memoized");
        if let Some(l) = lens {
            let elements = rv.elements(&base, &dirty);
            if let SelectionOutcome::Resolved(sel) = projection::resolve_config_flag(&elements, l) {
                let projected = rv.projected_findings(&base, &config, &dirty, &sel);
                let full = saved_findings(&root, &dirty, Some(l));
                assert_eq!(key(&projected), key(&full), "{tag} case {n} (seed {seed}) in {l}: {what:?}");
            }
        }
        checked += 1;
    }
    let _ = std::fs::remove_dir_all(&dir);
    checked
}

/// TC-TRS-LSP-054: for random single- and two-file edits — a reference added, removed or
/// retargeted (to an element, or to nothing), an id changed (to a fresh one or a duplicate), a
/// status, name or type changed, an element added (a new file) or removed (its frontmatter gone),
/// the YAML broken, a feature selection flipped, a sheet row added or removed — the incremental
/// findings equal a full validation of the saved edit, over the LSP test fixture, examples (a
/// single-file feature model, imported requirements with overlays, the product-line fixture) and
/// synthetic models; so do the projected findings of a selected Configuration. One test, because
/// a model's `[ids.prefixes]` are process-wide. `SYSCRIBE_INCR_CASES` / `SYSCRIBE_INCR_SEED`
/// widen or vary the run.
#[test]
fn incremental_findings_equal_a_full_validation() {
    let cases: usize = std::env::var("SYSCRIBE_INCR_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let seed: u64 = std::env::var("SYSCRIBE_INCR_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0x5eed_0429);
    let mut total = 0;
    total += property("fixture", &repo().join("crates/syscribe/tests/fixtures/model"), cases, seed, None);
    total += property("single-file-fm", &repo().join("examples/single-file-feature-model/model"), cases, seed ^ 1, Some("CONF-EX-CORTEXM"));
    total += property("reqif-overlay", &repo().join("examples/reqif-overlay/model"), cases / 2, seed ^ 2, None);
    total += property("ple-fixture", &repo().join("examples/ple-fixture/model"), cases / 2, seed ^ 3, None);
    let src = synth::temp_root("prop-src");
    synth::product_line(&src.join("pl"), 300);
    total += property("product-line", &src.join("pl"), cases, seed ^ 4, Some("CONF-SYN-001"));
    synth::flat(&src.join("flat"), 150);
    total += property("flat", &src.join("flat"), cases / 2, seed ^ 5, None);
    let _ = std::fs::remove_dir_all(&src);
    assert!(total >= cases * 4, "{total} cases ran");
}

// ---- Benchmark ----------------------------------------------------------------------------------------

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// TC-TRS-LSP-055: on 10,000-element models (a product line, and the flat model of the LSP latency
/// tests) the stages of a load and a full validation, then one-file-edit revalidations of the whole
/// model and of a Configuration's projection. Prints the numbers; fails above the 300 ms target
/// only in a release build.
#[test]
#[ignore = "builds 10,000-element models; run with `cargo test --release -p syscribe-model --test incremental_validation -- --ignored --nocapture`"]
fn benchmark_one_file_edit_on_10k_elements() {
    let release = !cfg!(debug_assertions);
    let mut worst: f64 = 0.0;
    for (tag, gen) in [("product-line", synth::product_line as fn(&Path, usize)), ("flat", synth::flat)] {
        let dir = synth::temp_root(&format!("bench-{tag}"));
        gen(&dir.join("model"), 10_000);
        let root = dir.join("model").canonicalize().unwrap();
        let t = Instant::now();
        let base = walk_model(&root).unwrap();
        let walk = t.elapsed();
        let t = Instant::now();
        let _resolver = Resolver::new(&base);
        let resolver = t.elapsed();
        let config = ValidateConfig::with_model_root(&root);
        let t = Instant::now();
        let rv = Revalidator::new(&root, &base);
        let index = t.elapsed();
        let (full_t, stages) = syscribe_model::stage_timer::record(|| {
            let t = Instant::now();
            std::hint::black_box(validate_with_config(&base, &config));
            t.elapsed()
        });
        eprintln!(
            "== {tag}: {} elements | walk {:.1} ms | resolver {:.1} ms | revalidator index {:.1} ms | full validation {:.1} ms",
            base.len(),
            ms(walk),
            ms(resolver),
            ms(index),
            ms(full_t)
        );
        let mut top: Vec<_> = stages.iter().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1));
        for (label, d) in top.iter().take(15) {
            eprintln!("     validate stage {label:<24} {:7.2} ms", ms(*d));
        }
        let (req, tc) = match tag {
            "product-line" => (
                root.join(format!("Pkg000/Requirements/{}.md", synth::req_id(0, 10))),
                root.join(format!("Pkg000/Verification/{}.md", synth::tc_id(0, 10))),
            ),
            _ => (root.join("Pkg000/REQ-SYN-00000.md"), root.join("Pkg001/TC-SYN-00001.md")),
        };
        let req_text = std::fs::read_to_string(&req).unwrap();
        let tc_text = std::fs::read_to_string(&tc).unwrap();
        let edits: Vec<(&str, PathBuf, String)> = vec![
            ("status", req.clone(), req_text.replace("status: draft", "status: review").replace("status: approved", "status: review")),
            ("reference", tc.clone(), tc_text.replace("verifies: [", "verifies: [REQ-NOPE-001, ")),
            ("id", req.clone(), req_text.replacen("id: REQ-SYN-", "id: REQ-SYN-9", 1)),
            (
                "new file",
                root.join("Pkg000/REQ-SYN-999999.md"),
                "---\ntype: Requirement\nid: REQ-SYN-999999\nname: \"N\"\nstatus: draft\nreqDomain: software\n---\n\nThe system shall n.\n".to_string(),
            ),
        ];
        let lens = (tag == "product-line").then_some("CONF-SYN-001");
        for (what, path, text) in edits {
            let dirty = vec![(path, text)];
            let (mut splice, mut whole, mut projected) = (Vec::new(), Vec::new(), Vec::new());
            for _ in 0..5 {
                // A fresh memo per run, or the repeats would be answered from it.
                let rv = Revalidator::new(&root, &base);
                let t = Instant::now();
                drop(std::hint::black_box(rv.elements(&base, &dirty)));
                splice.push(ms(t.elapsed()));
                let t = Instant::now();
                std::hint::black_box(rv.findings(&base, &config, &dirty));
                whole.push(ms(t.elapsed()));
                if let Some(l) = lens {
                    let rv = Revalidator::new(&root, &base);
                    let t = Instant::now();
                    let elements = rv.elements(&base, &dirty);
                    if let SelectionOutcome::Resolved(sel) = projection::resolve_config_flag(&elements, l) {
                        std::hint::black_box(rv.projected_findings(&base, &config, &dirty, &sel));
                    }
                    projected.push(ms(t.elapsed()));
                }
            }
            let (s, w) = (median(splice), median(whole));
            worst = worst.max(w);
            let p = if projected.is_empty() {
                String::new()
            } else {
                let p = median(projected);
                worst = worst.max(p);
                format!(" | projected findings ({}) {p:.1} ms", lens.unwrap_or_default())
            };
            eprintln!("   one-file edit ({what:<9}): splice {s:.1} ms | whole-model findings {w:.1} ms{p}");
            if let (Some(l), "status") = (lens, what) {
                let rv = Revalidator::new(&root, &base);
                let (_, stages) = syscribe_model::stage_timer::record(|| {
                    let elements = rv.elements(&base, &dirty);
                    syscribe_model::stage_timer::mark("splice");
                    let r = projection::resolve_config_flag(&elements, l);
                    syscribe_model::stage_timer::mark("resolve the selection");
                    if let SelectionOutcome::Resolved(sel) = r {
                        std::hint::black_box(rv.projected_findings(&base, &config, &dirty, &sel));
                    }
                });
                let mut top: Vec<_> = stages.iter().collect();
                top.sort_by(|a, b| b.1.cmp(&a.1));
                for (label, d) in top.iter().take(12) {
                    eprintln!("     projected stage {label:<24} {:7.2} ms", ms(*d));
                }
            }
            std::hint::black_box(rv.findings(&base, &config, &dirty));
            let t = Instant::now();
            std::hint::black_box(rv.findings(&base, &config, &dirty));
            eprintln!("   the same overlay again (memo): {:.3} ms", ms(t.elapsed()));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    eprintln!("worst one-file-edit revalidation: {worst:.1} ms ({} build)", if release { "release" } else { "debug" });
    if release {
        assert!(worst <= 300.0, "one-file-edit revalidation took {worst:.1} ms on 10,000 elements (target 300 ms)");
    }
}

