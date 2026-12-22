//! TC-TRS-CAPS-003 (GH #629, `ADR-SYS-CAPS-001`): every version string names the build. The assertions are
//! structural, never a particular commit: a checkout, a tarball and a dirty tree all pass.

mod common;

use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

use syscribe_model::build_info::sources;

fn run(model: Option<&Path>, args: &[&str]) -> (String, String, i32) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_syscribe"));
    if let Some(m) = model {
        c.arg("-m").arg(m);
    }
    let o = c.args(args).stdin(Stdio::null()).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
}

/// The version `--version` prints, without the `syscribe ` prefix.
fn printed_version() -> String {
    let (o, e, c) = run(None, &["--version"]);
    assert_eq!(c, 0, "{e}");
    o.trim().strip_prefix("syscribe ").unwrap_or_else(|| panic!("{o}")).to_string()
}

fn is_hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// `<cargo version>[+<8 hex>[.dirty]]`.
fn assert_shape(v: &str) {
    let cargo = env!("CARGO_PKG_VERSION");
    let rest = v.strip_prefix(cargo).unwrap_or_else(|| panic!("{v} starts with {cargo}"));
    if rest.is_empty() {
        return;
    }
    let meta = rest.strip_prefix('+').unwrap_or_else(|| panic!("build metadata after +: {v}"));
    let sha = meta.strip_suffix(".dirty").unwrap_or(meta);
    assert!(is_hex(sha, 8), "8 hex digits of the commit: {v}");
}

#[test]
fn version_prints_the_cargo_version_with_the_build() {
    let v = printed_version();
    assert_shape(&v);
    for spelling in [&["-V"][..], &["version"][..]] {
        let (o, _e, c) = run(None, spelling);
        assert_eq!(c, 0);
        assert_eq!(o.trim(), format!("syscribe {v}"), "{spelling:?}");
    }
    assert_eq!(syscribe_model::build_info::full_version(), v);
}

#[test]
fn capabilities_reports_the_build() {
    let (o, _e, c) = run(None, &["capabilities", "--json"]);
    assert_eq!(c, 0);
    let doc: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(doc["version"], env!("CARGO_PKG_VERSION"), "version stays the bare Cargo version");
    let b = &doc["build"];
    let v = printed_version();
    match b["commit"].as_str() {
        Some(sha) => {
            assert!(is_hex(sha, 40), "{b}");
            assert!(v.contains(&format!("+{}", &sha[..8])), "{v} names {sha}");
            assert_eq!(v.ends_with(".dirty"), b["dirty"] == true, "{v} {b}");
        }
        None => {
            assert!(b["commit"].is_null(), "{b}");
            assert_eq!(v, env!("CARGO_PKG_VERSION"), "no commit, bare version");
            assert_eq!(b["source"], "unknown", "{b}");
        }
    }
    assert!(b["dirty"].is_boolean() || b["dirty"].is_null(), "{b}");
    assert!(["git", "env", "cargo-vcs-info", "archive", "unknown"].contains(&b["source"].as_str().unwrap()), "{b}");
    let release = !env!("CARGO_PKG_VERSION").contains('-') && b["dirty"] != true;
    assert_eq!(b["release"], release, "{b}");
    let (t, _e, _c) = run(None, &["capabilities"]);
    assert!(t.contains(&format!("# syscribe {v}")), "{t}");
}

#[test]
fn mcp_lsp_and_export_record_the_same_version_string() {
    let v = printed_version();
    let model = common::fixture_copy();
    let mut mcp = common::Mcp::start(&model);
    let init = mcp.initialize();
    let info = init.pointer("/serverInfo").or_else(|| init.pointer("/result/serverInfo")).unwrap_or_else(|| panic!("{init}"));
    assert_eq!(info["version"], v.as_str(), "{info}");
    mcp.close_stdin_and_wait(std::time::Duration::from_secs(20));
    let mut lsp = common::Lsp::start(&model);
    let init = lsp.initialize();
    assert_eq!(init["serverInfo"]["version"], v.as_str(), "{init}");
    lsp.shutdown();
    let (o, e, c) = run(Some(&model), &["export", "--resolved"]);
    assert_eq!(c, 0, "{e}");
    let d: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(d["meta"]["syscribeVersion"], v.as_str());
}

#[test]
fn min_version_ignores_build_metadata() {
    let root = std::env::temp_dir().join(format!("syscribe-bi-{}", std::process::id())).join("model");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    let core = env!("CARGO_PKG_VERSION").split(['-', '+']).next().unwrap().to_string();
    for declared in [format!("{core}+0123abcd"), format!("{core}+0123abcd.dirty"), format!(">={core}-dev+0123abcd")] {
        std::fs::write(root.join(".syscribe.toml"), format!("[syscribe]\nminVersion = \"{declared}\"\n")).unwrap();
        let (o, e, c) = run(Some(&root), &["validate"]);
        assert_eq!(c, 0, "{declared}: {o}{e}");
    }
    assert_eq!(syscribe_model::min_version::parse_version("0.67.0-dev+9cf454ce.dirty"), Some([0, 67, 0]));
}

#[test]
fn a_build_without_git_takes_the_commit_from_the_fallback_sources() {
    let sha = "9cf454ce1234567890abcdef1234567890abcdef";
    // SYSCRIBE_BUILD_COMMIT: a full commit, trimmed and lower-cased; anything else is no commit.
    let id = sources::from_env(&format!(" {} \n", sha.to_uppercase())).unwrap();
    assert_eq!((id.sha.as_str(), id.dirty, id.source), (sha, None, "env"));
    assert!(sources::from_env("").is_none() && sources::from_env("9cf454ce").is_none() && sources::from_env("not-a-sha").is_none());
    // `.cargo_vcs_info.json` as `cargo package` writes it, clean (no `dirty` key) and dirty.
    let clean = format!("{{\n  \"git\": {{\n    \"sha1\": \"{sha}\"\n  }},\n  \"path_in_vcs\": \"crates/syscribe-model\"\n}}");
    let id = sources::from_cargo_vcs_info(&clean).unwrap();
    assert_eq!((id.sha.as_str(), id.dirty, id.source), (sha, Some(false), "cargo-vcs-info"));
    let dirty = format!("{{\"git\":{{\"sha1\":\"{sha}\",\"dirty\":true}},\"path_in_vcs\":\"\"}}");
    assert_eq!(sources::from_cargo_vcs_info(&dirty).unwrap().dirty, Some(true));
    assert!(sources::from_cargo_vcs_info("{}").is_none());
    // The `export-subst` file: expanded by `git archive`, or still the placeholder in a checkout.
    let id = sources::from_archive(&format!("{sha}\n")).unwrap();
    assert_eq!((id.sha.as_str(), id.dirty, id.source), (sha, None, "archive"));
    assert!(sources::from_archive("$Format:%H$\n").is_none());
    // The version string: SemVer build metadata, `.dirty` because a second `+` is invalid.
    assert_eq!(sources::full_version("0.67.0-dev", None), "0.67.0-dev");
    let clean = sources::Ident { sha: sha.into(), dirty: Some(false), source: "git" };
    assert_eq!(sources::full_version("0.67.0-dev", Some(&clean)), "0.67.0-dev+9cf454ce");
    let dirty = sources::Ident { sha: sha.into(), dirty: Some(true), source: "git" };
    assert_eq!(sources::full_version("0.67.0", Some(&dirty)), "0.67.0+9cf454ce.dirty");
    // The archive file is in the tree and marked for expansion.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let attrs = std::fs::read_to_string(root.join(".gitattributes")).unwrap();
    assert!(attrs.lines().any(|l| l.starts_with("crates/syscribe-model/build-commit.txt") && l.contains("export-subst")), "{attrs}");
    let file = std::fs::read_to_string(root.join("crates/syscribe-model/build-commit.txt")).unwrap();
    assert!(file.contains("$Format:%H$") || sources::from_archive(&file).is_some(), "{file}");
}
