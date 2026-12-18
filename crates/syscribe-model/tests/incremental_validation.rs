//! Incremental revalidation (GH #429): `TC-TRS-LSP-054` (the property test: for random edits,
//! the incremental findings equal a full validation's) and `TC-TRS-LSP-055` (the 10,000-element
//! benchmark, ignored; run in release).

mod synth;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::incremental::Revalidator;
use syscribe_model::projection::{self, SelectionOutcome};
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::{validate_with_config, Finding};
use syscribe_model::walker::walk_model;

// ---- A small deterministic PRNG (no dependency) ------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

// ---- Models --------------------------------------------------------------------------------------

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A sortable key of a finding list: incremental and full findings are compared as multisets.
fn key(fs: &[Finding]) -> Vec<(String, String, String, String)> {
    let mut v: Vec<_> = fs.iter().map(|f| (f.code.to_string(), f.file.clone(), f.message.clone(), format!("{:?}", f.severity))).collect();
    v.sort();
    v
}

// ---- Edits -----------------------------------------------------------------------------------------

/// The stable ids and qualified names a reference may name, and the files and directories to edit.
struct Vocab {
    ids: Vec<String>,
    qnames: Vec<String>,
    dirs: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Vocab {
    fn of(root: &Path, elements: &[RawElement]) -> Vocab {
        let mut ids: Vec<String> = elements.iter().filter_map(|e| e.frontmatter.id.clone()).collect();
        ids.sort();
        ids.dedup();
        let qnames: Vec<String> = elements.iter().map(|e| e.qualified_name.clone()).filter(|q| !q.is_empty()).collect();
        let mut files: Vec<PathBuf> = elements
            .iter()
            .map(|e| PathBuf::from(&e.file_path))
            .filter(|p| p.extension().is_some_and(|x| x == "md") && p.starts_with(root) && p.exists())
            .collect();
        files.sort();
        files.dedup();
        let mut dirs: Vec<PathBuf> = files.iter().filter_map(|p| p.parent().map(Path::to_path_buf)).collect();
        dirs.sort();
        dirs.dedup();
        Vocab { ids, qnames, dirs, files }
    }

    fn target(&self, rng: &mut Rng) -> String {
        match rng.below(4) {
            0 => format!("REQ-NOPE-{:03}", rng.below(1000)),
            1 if !self.qnames.is_empty() => rng.pick(&self.qnames).clone(),
            _ if !self.ids.is_empty() => rng.pick(&self.ids).clone(),
            _ => "Nothing::Here".to_string(),
        }
    }
}

const REF_KEYS: &[&str] = &["derivedFrom", "verifies", "satisfies", "typedBy", "supertype", "breakdownAdr", "appliesWhen", "refines", "allocatedTo"];
const STATUSES: &[&str] = &["draft", "review", "approved", "implemented", "verified", "active", "accepted", "proposed", "retired", "bogus"];

/// The index of the closing `---` line of the frontmatter, if any.
fn fm_end(lines: &[String]) -> Option<usize> {
    if lines.first().map(String::as_str) != Some("---") {
        return None;
    }
    lines.iter().skip(1).position(|l| l == "---").map(|i| i + 1)
}

/// One random edit of `text`, described; `None` when the chosen kind does not apply.
fn edit_text(rng: &mut Rng, vocab: &Vocab, text: &str) -> Option<(String, String)> {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let end = fm_end(&lines);
    let top = |lines: &Vec<String>| -> Vec<usize> { (1..end.unwrap_or(0)).filter(|&i| !lines[i].starts_with(' ') && !lines[i].starts_with('-')).collect() };
    let what;
    match rng.below(11) {
        // Change a reference: a known id/qname in a frontmatter value becomes another target.
        0 => {
            let end = end?;
            let cands: Vec<usize> = (1..end).filter(|&i| !lines[i].starts_with("id:") && (lines[i].contains("::") || lines[i].contains('-'))).collect();
            if cands.is_empty() {
                return None;
            }
            let i = *rng.pick(&cands);
            let line = lines[i].clone();
            let from = vocab.ids.iter().chain(&vocab.qnames).filter(|t| line.contains(t.as_str())).max_by_key(|t| t.len())?.clone();
            let to = vocab.target(rng);
            lines[i] = line.replacen(&from, &to, 1);
            what = format!("change reference {from} -> {to}");
        }
        // Remove a reference field (and its block-list entries).
        1 => {
            let cands: Vec<usize> = top(&lines).into_iter().filter(|&i| REF_KEYS.iter().any(|k| lines[i].starts_with(&format!("{k}:")))).collect();
            if cands.is_empty() {
                return None;
            }
            let i = *rng.pick(&cands);
            what = format!("remove `{}`", lines[i]);
            lines.remove(i);
            while lines.get(i).is_some_and(|l| l.starts_with("  - ") && !l.contains(": ")) {
                lines.remove(i);
            }
        }
        // Add a reference field (possibly one already there: a duplicate key).
        2 => {
            let end = end?;
            let k = *rng.pick(&["derivedFrom", "verifies", "satisfies", "supertype", "typedBy", "breakdownAdr"]);
            let t = vocab.target(rng);
            let line = if matches!(k, "supertype" | "typedBy" | "breakdownAdr") { format!("{k}: {t}") } else { format!("{k}: [{t}]") };
            what = format!("add `{line}`");
            lines.insert(end, line);
        }
        // Change the id: to a fresh one, or to another element's (a duplicate).
        3 => {
            let i = top(&lines).into_iter().find(|&i| lines[i].starts_with("id:"))?;
            let old = lines[i][3..].trim().to_string();
            let new = if rng.below(2) == 0 && !vocab.ids.is_empty() { rng.pick(&vocab.ids).clone() } else { format!("{old}9") };
            what = format!("change id {old} -> {new}");
            lines[i] = format!("id: {new}");
        }
        // Change the status.
        4 => {
            let i = top(&lines).into_iter().find(|&i| lines[i].starts_with("status:"))?;
            let s = *rng.pick(STATUSES);
            what = format!("status -> {s}");
            lines[i] = format!("status: {s}");
        }
        // Remove the element: the document keeps no frontmatter, or no text at all.
        5 => {
            what = "remove the element".to_string();
            lines = if rng.below(2) == 0 { Vec::new() } else { vec!["Just prose.".to_string()] };
        }
        // Break the YAML.
        6 => {
            let end = end?;
            what = "break the YAML".to_string();
            lines.insert(end, "broken: [unclosed".to_string());
        }
        // Change the display name (sometimes to another element's basic name).
        7 => {
            let i = top(&lines).into_iter().find(|&i| lines[i].starts_with("name:"))?;
            let n = if rng.below(2) == 0 || vocab.qnames.is_empty() {
                "\"Renamed thing\"".to_string()
            } else {
                rng.pick(&vocab.qnames).rsplit("::").next().unwrap_or("X").to_string()
            };
            what = format!("name -> {n}");
            lines[i] = format!("name: {n}");
        }
        // Flip a feature selection of a Configuration.
        8 => {
            let cands: Vec<usize> = (0..end.unwrap_or(0)).filter(|&i| lines[i].ends_with(": true") || lines[i].ends_with(": false")).collect();
            if cands.is_empty() {
                return None;
            }
            let i = *rng.pick(&cands);
            let l = lines[i].clone();
            lines[i] = if l.ends_with(": true") { l.replace(": true", ": false") } else { l.replace(": false", ": true") };
            what = format!("flip `{l}`");
        }
        // Remove or add a `featureTree:` row (an element a sheet synthesizes).
        9 => {
            let at = lines.iter().position(|l| l == "featureTree:")?;
            let rows: Vec<usize> = (at + 1..end?).filter(|&i| lines[i].starts_with("  - name:")).collect();
            if rng.below(2) == 0 && !rows.is_empty() {
                let i = *rng.pick(&rows);
                what = format!("remove row `{}`", lines[i]);
                lines.remove(i);
                while lines.get(i).is_some_and(|l| l.starts_with("    ")) {
                    lines.remove(i);
                }
            } else {
                what = "add a row".to_string();
                lines.insert(at + 1, format!("  - name: Added{}\n    groupKind: optional", rng.below(100)));
            }
        }
        // Change the type.
        _ => {
            let i = top(&lines).into_iter().find(|&i| lines[i].starts_with("type:"))?;
            let t = *rng.pick(&["Requirement", "TestCase", "PartDef", "Part", "ADR", "Package", "NoSuchType"]);
            what = format!("type -> {t}");
            lines[i] = format!("type: {t}");
        }
    }
    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    (out != text).then_some((what, out))
}

/// A new document: an element of a random kind naming a random target.
fn new_document(rng: &mut Rng, vocab: &Vocab, n: usize) -> (PathBuf, String) {
    let dir = rng.pick(&vocab.dirs).clone();
    let t = vocab.target(rng);
    let (file, text) = match rng.below(4) {
        0 => (
            format!("REQ-NEW-{n:03}.md"),
            format!("---\ntype: Requirement\nid: REQ-NEW-{n:03}\nname: \"New\"\nstatus: approved\nreqDomain: software\nreqClass: system\nderivedFrom: [{t}]\n---\n\nThe system shall be new.\n"),
        ),
        1 => (
            format!("TC-NEW-{n:03}.md"),
            format!("---\ntype: TestCase\nid: TC-NEW-{n:03}\nname: \"New test\"\nstatus: active\ntestLevel: L2\nverifies: [{t}]\n---\n\n```gherkin\nFeature: F\n  Scenario: S\n    Given a\n    Then b\n```\n"),
        ),
        2 => (format!("NewPart{n:03}.md"), format!("---\ntype: PartDef\nname: NewPart{n:03}\nsatisfies: [{t}]\n---\n\nNew part.\n")),
        // An existing element's id again (a duplicate), at the front of its directory's walk order.
        _ => (
            "AaaFirst.md".to_string(),
            format!(
                "---\ntype: Requirement\nid: {}\nname: \"Dup\"\nstatus: draft\nreqDomain: software\n---\n\nThe system shall dup.\n",
                if vocab.ids.is_empty() { "REQ-DUP-001".to_string() } else { rng.pick(&vocab.ids).clone() }
            ),
        ),
    };
    (dir.join(file), text)
}

/// One random overlay: one edited document (sometimes two, sometimes a new one).
fn random_overlay(rng: &mut Rng, vocab: &Vocab, n: usize) -> (Vec<String>, Vec<(PathBuf, String)>) {
    let docs = if rng.below(5) == 0 { 2 } else { 1 };
    let mut what = Vec::new();
    let mut dirty: Vec<(PathBuf, String)> = Vec::new();
    while dirty.len() < docs {
        if rng.below(8) == 0 {
            let (p, t) = new_document(rng, vocab, n * 10 + dirty.len());
            if dirty.iter().any(|(q, _)| *q == p) || p.exists() {
                continue;
            }
            what.push(format!("new {}", p.display()));
            dirty.push((p, t));
            continue;
        }
        let p = rng.pick(&vocab.files).clone();
        if dirty.iter().any(|(q, _)| *q == p) {
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap();
        for _ in 0..8 {
            if let Some((w, t)) = edit_text(rng, vocab, &text) {
                what.push(format!("{}: {w}", p.display()));
                dirty.push((p.clone(), t));
                break;
            }
        }
    }
    dirty.sort_by(|a, b| a.0.cmp(&b.0));
    (what, dirty)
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

