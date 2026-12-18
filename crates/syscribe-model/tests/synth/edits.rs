//! Random edits of a model's documents (GH #429), shared by the incremental-validation property test
//! (`TC-TRS-LSP-054`) and the guarded-write property test (GH #583).

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use syscribe_model::element::RawElement;

// ---- A small deterministic PRNG (no dependency) ------------------------------------------------

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

// ---- Models --------------------------------------------------------------------------------------

pub fn copy_dir(from: &Path, to: &Path) {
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


// ---- Edits -----------------------------------------------------------------------------------------

/// The stable ids and qualified names a reference may name, and the files and directories to edit.
pub struct Vocab {
    pub ids: Vec<String>,
    pub qnames: Vec<String>,
    pub dirs: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

impl Vocab {
    pub fn of(root: &Path, elements: &[RawElement]) -> Vocab {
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

    pub fn target(&self, rng: &mut Rng) -> String {
        match rng.below(4) {
            0 => format!("REQ-NOPE-{:03}", rng.below(1000)),
            1 if !self.qnames.is_empty() => rng.pick(&self.qnames).clone(),
            _ if !self.ids.is_empty() => rng.pick(&self.ids).clone(),
            _ => "Nothing::Here".to_string(),
        }
    }
}

pub const REF_KEYS: &[&str] = &["derivedFrom", "verifies", "satisfies", "typedBy", "supertype", "breakdownAdr", "appliesWhen", "refines", "allocatedTo"];
pub const STATUSES: &[&str] = &["draft", "review", "approved", "implemented", "verified", "active", "accepted", "proposed", "retired", "bogus"];

/// The index of the closing `---` line of the frontmatter, if any.
pub fn fm_end(lines: &[String]) -> Option<usize> {
    if lines.first().map(String::as_str) != Some("---") {
        return None;
    }
    lines.iter().skip(1).position(|l| l == "---").map(|i| i + 1)
}

/// One random edit of `text`, described; `None` when the chosen kind does not apply.
pub fn edit_text(rng: &mut Rng, vocab: &Vocab, text: &str) -> Option<(String, String)> {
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
pub fn new_document(rng: &mut Rng, vocab: &Vocab, n: usize) -> (PathBuf, String) {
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
pub fn random_overlay(rng: &mut Rng, vocab: &Vocab, n: usize) -> (Vec<String>, Vec<(PathBuf, String)>) {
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

