//! TC-TRS-MINVER-004 (GH #629, `ADR-SYS-CAPS-001`): one version for the four crates, a `-dev` build that satisfies its
//! release's `minVersion`, and the release workflow's tag check.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn package_version(toml_text: &str) -> String {
    let doc: toml::Table = toml_text.parse().unwrap();
    doc["package"]["version"].as_str().unwrap().to_string()
}

#[test]
fn every_crate_and_the_lockfile_carry_one_version() {
    let want = env!("CARGO_PKG_VERSION");
    for c in ["syscribe", "syscribe-model", "syscribe-server", "syscribe-fmi"] {
        let text = std::fs::read_to_string(repo(&format!("crates/{c}/Cargo.toml"))).unwrap();
        assert_eq!(package_version(&text), want, "{c}");
    }
    let lock: toml::Table = std::fs::read_to_string(repo("Cargo.lock")).unwrap().parse().unwrap();
    for p in lock["package"].as_array().unwrap() {
        let name = p["name"].as_str().unwrap();
        if ["syscribe", "syscribe-model", "syscribe-server", "syscribe-fmi"].contains(&name) {
            assert_eq!(p["version"].as_str(), Some(want), "Cargo.lock {name}");
        }
    }
}

fn validate_with_min(min: &str) -> (String, i32) {
    let root = std::env::temp_dir().join(format!("syscribe-rv-{}-{}", std::process::id(), min.replace(['>', '='], "_"))).join("model");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    std::fs::write(root.join(".syscribe.toml"), format!("[syscribe]\nminVersion = \"{min}\"\n")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&root).arg("validate").stdin(Stdio::null()).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

#[test]
fn a_prerelease_build_satisfies_the_minimum_of_its_release() {
    // `0.67.0-dev` satisfies `minVersion = "0.67.0"` (the pre-release is ignored, like Cargo's rust-version), and
    // the next patch is still refused.
    let core = env!("CARGO_PKG_VERSION").split(['-', '+']).next().unwrap();
    let (out, code) = validate_with_min(core);
    assert_eq!(code, 0, "{core}: {out}");
    let n: Vec<u64> = core.split('.').map(|p| p.parse().unwrap()).collect();
    let next = format!("{}.{}.{}", n[0], n[1], n[2] + 1);
    let (out, code) = validate_with_min(&next);
    assert_eq!(code, 1, "{next}: {out}");
    let p = syscribe_model::min_version::parse_version;
    assert_eq!(p("0.67.0-dev"), p("0.67.0"));
    assert!(p("0.67.0-dev") > p("0.66.0"));
}

/// Run the release workflow's tag check against a crate manifest carrying `version`.
#[cfg(unix)]
fn tag_check(tag: &str, version: &str) -> i32 {
    let dir = std::env::temp_dir().join(format!("syscribe-tag-{}-{tag}-{version}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = dir.join("Cargo.toml");
    std::fs::write(&manifest, format!("[package]\nname = \"syscribe\"\nversion = \"{version}\"\nedition = \"2021\"\n")).unwrap();
    let o = Command::new("bash").arg(repo(".github/scripts/check-release-tag.sh")).arg(tag).arg(&manifest).output().unwrap();
    o.status.code().unwrap_or(-1)
}

#[cfg(unix)]
#[test]
fn the_release_tag_check_accepts_only_the_exact_release_version() {
    assert_eq!(tag_check("v0.67.0", "0.67.0"), 0);
    assert_ne!(tag_check("v0.67.0", "0.67.0-dev"), 0, "a pre-release is never released");
    assert_ne!(tag_check("v0.67.0-dev", "0.67.0-dev"), 0, "a pre-release is never released");
    assert_ne!(tag_check("v0.67.1", "0.67.0"), 0, "tag and crate differ");
    assert_ne!(tag_check("0.67.0", "0.67.0"), 0, "the tag starts with v");
    let wf = std::fs::read_to_string(repo(".github/workflows/release.yml")).unwrap();
    assert!(wf.contains(".github/scripts/check-release-tag.sh"), "the workflow runs the check");
    assert!(wf.contains("SYSCRIBE_BUILD_COMMIT"), "the workflow names the commit for builds without .git");
    // `cross` builds in a container: the variable must be passed through.
    let cross = std::fs::read_to_string(repo("Cross.toml")).unwrap();
    assert!(cross.contains("SYSCRIBE_BUILD_COMMIT"), "{cross}");
}

#[test]
fn the_release_process_documents_the_dev_step_and_the_tag_check() {
    let doc = std::fs::read_to_string(repo("docs/releases/process.md")).unwrap();
    assert!(doc.contains("-dev"), "the post-release -dev step");
    assert!(doc.contains("check-release-tag.sh"), "the tag check");
    let nav = std::fs::read_to_string(repo("mkdocs.yml")).unwrap();
    assert!(nav.contains("releases/process.md"), "in the docs navigation");
    assert!(Path::new(&repo("docs/releases/index.md")).exists());
}
