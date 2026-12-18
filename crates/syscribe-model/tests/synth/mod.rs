//! Synthetic models for the incremental-validation benchmark and property test (GH #429).
//!
//! [`product_line`] writes a ~`n`-element product-line model: a feature model with
//! configurations, and packages of requirement trees (parents decomposed by an ADR into
//! children), the PartDefs that satisfy the leaves, Parts typed by them, and the TestCases that
//! verify every requirement (L2 for leaves, L3 for parents), some gated by `appliesWhen:`.
//! [`flat`] writes the flat model of the LSP latency tests (`lsp_validate_on_type.rs`).

#![allow(dead_code)]

pub mod edits;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// A fresh, empty directory under the system temp dir.
pub fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe-incr-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// Elements per package in [`product_line`].
pub const PER_PACKAGE: usize = 100;
/// Features in [`product_line`]'s feature model.
pub const FEATURES: usize = 40;
/// Configurations in [`product_line`].
pub const CONFIGS: usize = 10;

pub fn req_id(p: usize, j: usize) -> String {
    format!("REQ-SYN-{:06}", p * 100 + j)
}
pub fn tc_id(p: usize, j: usize) -> String {
    format!("TC-SYN-{:06}", p * 100 + j)
}
pub fn adr_id(p: usize) -> String {
    format!("ADR-SYN-{:04}", p)
}

/// Write the product-line model with about `n` elements (whole packages of [`PER_PACKAGE`]).
pub fn product_line(root: &Path, n: usize) {
    let pkgs = (n / PER_PACKAGE).max(1);
    write(root, "_index.md", "---\ntype: Package\nname: Synthetic\n---\n\nA synthetic product line.\n");
    write(root, "Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nThe feature model.\n");
    for k in 0..FEATURES {
        write(
            root,
            &format!("Features/F{k:03}.md"),
            &format!("---\ntype: FeatureDef\nid: FEAT-SYN-F{k:03}\nname: F{k:03}\n---\n\nOptional feature {k}.\n"),
        );
    }
    write(root, "Configurations/_index.md", "---\ntype: Package\nname: Configurations\n---\n\nThe variants.\n");
    for c in 0..CONFIGS {
        let mut feats = String::new();
        for k in 0..FEATURES {
            let _ = writeln!(feats, "  Features::F{k:03}: {}", (k + c) % 3 == 0);
        }
        write(
            root,
            &format!("Configurations/CONF-SYN-{c:03}.md"),
            &format!(
                "---\ntype: Configuration\nid: CONF-SYN-{c:03}\nname: \"Variant {c}\"\nstatus: approved\nfeatureModel: Features\nfeatures:\n{feats}---\n\nVariant {c}.\n"
            ),
        );
    }
    for p in 0..pkgs {
        let pkg = format!("Pkg{p:03}");
        write(root, &format!("{pkg}/_index.md"), &format!("---\ntype: Package\nname: {pkg}\n---\n\nSubsystem {p}.\n"));
        write(
            root,
            &format!("{pkg}/{}.md", adr_id(p)),
            &format!("---\ntype: ADR\nid: {}\nname: \"Breakdown of subsystem {p}\"\nstatus: accepted\n---\n\nDecompose subsystem {p}.\n", adr_id(p)),
        );
        // 6 parents (j = 0..6), each with 4 children (j = 10 + 4 * parent + c).
        for parent in 0..6 {
            let status = if parent % 2 == 0 { "approved" } else { "draft" };
            let gate = if parent == 5 { format!("appliesWhen: Features::F{:03}\n", p % FEATURES) } else { String::new() };
            write(
                root,
                &format!("{pkg}/Requirements/{}.md", req_id(p, parent)),
                &format!(
                    "---\ntype: Requirement\nid: {}\nname: \"Parent {parent} of {pkg}\"\nstatus: {status}\nreqDomain: software\nreqClass: system\n{gate}---\n\nThe subsystem shall do {p}.{parent}.\n",
                    req_id(p, parent)
                ),
            );
            write(
                root,
                &format!("{pkg}/Verification/{}.md", tc_id(p, parent)),
                &tc(&tc_id(p, parent), &req_id(p, parent), "L3"),
            );
            for c in 0..4 {
                let j = 10 + 4 * parent + c;
                write(
                    root,
                    &format!("{pkg}/Requirements/{}.md", req_id(p, j)),
                    &format!(
                        "---\ntype: Requirement\nid: {}\nname: \"Child {c} of parent {parent}\"\nstatus: {status}\nreqDomain: software\nreqClass: system\nderivedFrom: [{}]\nbreakdownAdr: {}\n{gate}---\n\nThe component shall do {p}.{j}.\n",
                        req_id(p, j),
                        req_id(p, parent),
                        adr_id(p)
                    ),
                );
                // Every leaf but the last of each parent is verified: some W002 findings remain.
                if c < 3 {
                    write(root, &format!("{pkg}/Verification/{}.md", tc_id(p, j)), &tc(&tc_id(p, j), &req_id(p, j), "L2"));
                }
                write(
                    root,
                    &format!("{pkg}/Design/Comp{j:02}.md"),
                    &format!(
                        "---\ntype: PartDef\nname: Comp{j:02}\ndomain: software\nsatisfies: [{}]\n{}---\n\nComponent {j} of {pkg}.\n",
                        req_id(p, j),
                        if j > 10 { format!("supertype: {pkg}::Design::Comp10\n") } else { String::new() }
                    ),
                );
            }
        }
        // 1 index + 1 ADR + 6 parents + 6 parent TCs + 24 children + 18 child TCs + 24 PartDefs = 80;
        // 20 Parts make it 100.
        for u in 0..20 {
            write(
                root,
                &format!("{pkg}/Usage/Unit{u:02}.md"),
                &format!("---\ntype: Part\nname: Unit{u:02}\ntypedBy: {pkg}::Design::Comp{:02}\ndomain: software\n---\n\nUnit {u}.\n", 10 + u),
            );
        }
    }
}

fn tc(id: &str, verifies: &str, level: &str) -> String {
    format!(
        "---\ntype: TestCase\nid: {id}\nname: \"Verify {verifies}\"\nstatus: active\ntestLevel: {level}\nverifies: [{verifies}]\n---\n\n```gherkin\nFeature: {verifies}\n  Scenario: it holds\n    Given the system\n    Then {verifies} holds\n```\n"
    )
}

/// The flat model of the LSP latency tests: `n` requirements, test cases and part definitions.
pub fn flat(root: &Path, n: usize) {
    for i in 0..n {
        let pkg = format!("Pkg{:03}", i % 100);
        let (file, text) = match i % 3 {
            0 => (
                format!("REQ-SYN-{i:05}.md"),
                format!("---\ntype: Requirement\nid: REQ-SYN-{i:05}\nname: \"Requirement {i}\"\nstatus: draft\nreqDomain: software\n---\n\nThe system shall {i}.\n"),
            ),
            1 => (
                format!("TC-SYN-{i:05}.md"),
                format!("---\ntype: TestCase\nid: TC-SYN-{i:05}\nname: \"Test {i}\"\nstatus: draft\ntestLevel: L1\nverifies: [REQ-SYN-{:05}]\n---\n", i - 1),
            ),
            _ => (format!("Part{i:05}.md"), format!("---\ntype: PartDef\nname: Part{i:05}\n---\n\nPart {i}.\n")),
        };
        write(root, &format!("{pkg}/{file}"), &text);
    }
}
