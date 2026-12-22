//! Build identity (GH #629, `ADR-SYS-CAPS-001`, `REQ-TRS-CAPS-003`): the commit this build came from, so every
//! version string can name it (`0.67.0-dev+9cf454ce[.dirty]`).
//!
//! Sources, in order: git (when this crate sits at `crates/syscribe-model/` of a work tree); the
//! `SYSCRIBE_BUILD_COMMIT` environment variable; `.cargo_vcs_info.json` (a `cargo package` tarball); the
//! `export-subst` file `build-commit.txt` (a `git archive` / GitHub source tarball); else none — the bare version.
//!
//! The script reruns only when `.git/HEAD`, the branch ref it names or `packed-refs` change (or the
//! fallback files / variable), so `dirty` is as of the last rerun, not the last edit of a file.

use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "build_identity.rs"]
#[allow(dead_code)]
mod build_identity;

use build_identity::Ident;

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let o = Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// A git path (`git rev-parse --git-path <p>`), absolute, when it exists.
fn git_path(dir: &Path, p: &str) -> Option<PathBuf> {
    let out = PathBuf::from(git(dir, &["rev-parse", "--git-path", p])?);
    let abs = if out.is_absolute() { out } else { dir.join(out) };
    abs.exists().then_some(abs)
}

fn from_git(dir: &Path) -> Option<Ident> {
    // Only this repository's own work tree: a vendored copy inside some other repository must not take its commit.
    if git(dir, &["rev-parse", "--show-prefix"])?.trim_end_matches('/') != "crates/syscribe-model" {
        return None;
    }
    let sha = build_identity::full_sha(&git(dir, &["rev-parse", "HEAD"])?)?;
    for p in ["HEAD", "packed-refs"] {
        if let Some(path) = git_path(dir, p) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    if let Some(branch) = git(dir, &["symbolic-ref", "-q", "HEAD"]) {
        if let Some(path) = git_path(dir, &branch) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    // `dirty` is as of the last rerun (HEAD or ref change), not the last edit: `.git/index` is not watched,
    // so staging never rebuilds every crate (ADR-SYS-CAPS-001). `--no-optional-locks`: never rewrite the index.
    let dirty = git(dir, &["--no-optional-locks", "status", "--porcelain", "--untracked-files=no"]).map(|s| !s.is_empty());
    Some(Ident { sha, dirty, source: "git" })
}

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let version = std::env::var("CARGO_PKG_VERSION").expect("cargo sets CARGO_PKG_VERSION");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_identity.rs");
    println!("cargo:rerun-if-env-changed=SYSCRIBE_BUILD_COMMIT");
    let vcs_info = dir.join(".cargo_vcs_info.json");
    let archive = dir.join("build-commit.txt");
    for f in [&vcs_info, &archive] {
        if f.exists() {
            println!("cargo:rerun-if-changed={}", f.display());
        }
    }
    let ident = from_git(&dir)
        .or_else(|| std::env::var("SYSCRIBE_BUILD_COMMIT").ok().and_then(|v| build_identity::from_env(&v)))
        .or_else(|| std::fs::read_to_string(&vcs_info).ok().and_then(|t| build_identity::from_cargo_vcs_info(&t)))
        .or_else(|| std::fs::read_to_string(&archive).ok().and_then(|t| build_identity::from_archive(&t)));
    let full = build_identity::full_version(&version, ident.as_ref());
    println!("cargo:rustc-env=SYSCRIBE_FULL_VERSION={full}");
    println!("cargo:rustc-env=SYSCRIBE_BUILD_SHA={}", ident.as_ref().map(|i| i.sha.as_str()).unwrap_or(""));
    let dirty = match ident.as_ref().and_then(|i| i.dirty) {
        Some(true) => "true",
        Some(false) => "false",
        None => "",
    };
    println!("cargo:rustc-env=SYSCRIBE_BUILD_DIRTY={dirty}");
    println!("cargo:rustc-env=SYSCRIBE_BUILD_SOURCE={}", ident.as_ref().map(|i| i.source).unwrap_or("unknown"));
}
