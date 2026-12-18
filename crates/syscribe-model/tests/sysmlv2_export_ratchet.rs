//! `REQ-TRS-SYSMLV2-071`: a repository-level ratchet over `syscribe export-sysml`. Every
//! `.md`-native behavioural element (`ActionDef`/`Action`/`StateDef`/`State`) of the repository's
//! own models is exported, and the number of entries written as `// … not exported (…)` comments
//! is compared with a recorded budget: more is a regression, fewer means the budget must be
//! lowered here so the gain is locked in.

use std::path::{Path, PathBuf};

use syscribe_model::element::ElementType;
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::walker::walk_model;

/// Degraded behaviour entries over every repository model root. Four (`model_sil`'s guarded
/// `successionConnections:` entries) until `REQ-TRS-SYSMLV2-074`: the 0.57 parser reads
/// `first a if g then b;`, so they now export and read back identically.
const BUDGET: usize = 0;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn find_model_dirs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        // `wasm-plugins` is a parked, possibly untracked design: not part of the gate.
        if p.file_name().is_some_and(|n| n == "wasm-plugins") {
            continue;
        }
        if p.file_name().is_some_and(|n| n == "model") && p.join("_index.md").exists() {
            out.push(p.clone());
        }
        find_model_dirs(&p, out);
    }
}

/// Every repository model root. GH #572 (`REQ-TRS-SYSMLV2-109`) added `model_gti`'s actions, which
/// hold the GH #365 worked example (`Behavior::ReportFault`); GH #579 (`REQ-TRS-SYSMLV2-114`) the
/// rest of `model_gti`, its state machines included.
fn roots() -> Vec<PathBuf> {
    let r = repo_root();
    let mut v: Vec<PathBuf> = ["model", "model_auto", "model_mg", "model_sil", "model_gti"].iter().map(|d| r.join(d)).filter(|p| p.is_dir()).collect();
    find_model_dirs(&r.join("examples"), &mut v);
    v
}

/// GH #579: `model_gti`'s grid monitor and supervisor name feature parameters (`{{Features::GridProfile
/// .overVoltagePu}}`) in seven transitions' guards and timers. A placeholder has no SysML v2 form, so
/// those transitions stay comments with that reason until the owner decides how to export one
/// (`REQ-TRS-SYSMLV2-114`); they are counted here, apart from the budget, which stays 0.
const PLACEHOLDER_BUDGET: usize = 7;
const PLACEHOLDER_REASON: &str = "not exported (feature-parameter placeholder has no SysML v2 form)";

#[test]
fn behaviour_export_degradations_do_not_exceed_the_budget() {
    let mut total = 0usize;
    let mut behavioural = 0usize;
    let mut detail = Vec::new();
    let mut calls = 0usize;
    let mut placeholders = 0usize;
    let mut machines = 0usize;
    for root in roots() {
        let mut els = walk_model(&root).unwrap();
        // Only `.md`-native elements: a `.sysml`-ingested one is the export's input form already.
        els.retain(|e| !e.file_path.ends_with(".sysml") && !e.file_path.ends_with(".kerml"));
        if root.ends_with("model_gti") {
            machines += els.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::StateDef))).count();
        }
        calls += els
            .iter()
            .filter_map(|e| serde_yaml::to_string(&e.frontmatter.sub_actions).ok())
            .map(|y| y.matches("operation:").count())
            .sum::<usize>();
        behavioural += els
            .iter()
            .filter(|e| {
                matches!(
                    e.frontmatter.element_type,
                    Some(ElementType::ActionDef | ElementType::Action | ElementType::StateDef | ElementType::State)
                )
            })
            .count();
        let out = export_sysml(&els, None).unwrap();
        let (mut here, mut held) = (0usize, 0usize);
        for l in out.text.lines().filter(|l| l.trim_start().starts_with("// ") && l.contains(" not exported (")) {
            if l.contains(PLACEHOLDER_REASON) {
                held += 1;
            } else {
                here += 1;
                detail.push(format!("{}: {}", root.display(), l.trim()));
            }
        }
        // The report counts the same comment lines the text holds.
        assert_eq!(out.report.degraded_behaviour, here + held, "{}", root.display());
        placeholders += held;
        total += here;
    }
    assert!(machines >= 10, "the ratchet must see model_gti's state machines (saw {machines})");
    assert_eq!(placeholders, PLACEHOLDER_BUDGET, "feature-parameter placeholders left as comments");
    assert!(behavioural >= 8, "the ratchet must see the repository's behavioural elements (saw {behavioural})");
    assert!(calls >= 4, "the ratchet must see the GH #365 operation calls (saw {calls})");
    assert!(total <= BUDGET, "behaviour export regressed: {total} degraded entries, budget {BUDGET}\n{}", detail.join("\n"));
    assert!(total >= BUDGET, "behaviour export improved to {total}: lower BUDGET in this file from {BUDGET}\n{}", detail.join("\n"));
}
