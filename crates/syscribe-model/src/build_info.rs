//! Build identity (GH #629, `ADR-SYS-CAPS-001`, `REQ-TRS-CAPS-003`): the one version string every site prints or
//! records — `--version`, MCP/LSP `serverInfo`, `export --resolved` `meta`, baseline `tool_version`, coverage
//! `Basis.tool_version` — and the `build` object of `capabilities --json`.
//!
//! `build.rs` finds the commit (git, `SYSCRIBE_BUILD_COMMIT`, `.cargo_vcs_info.json`, the `export-subst` file
//! `build-commit.txt`, in that order). With none, the version is the bare Cargo version and the commit is unknown.
//! Comparisons never read this: [`crate::min_version::parse_version`] drops pre-release and build metadata.

/// The commit sources, shared with `build.rs` so they are tested like library code.
pub mod sources {
    include!("../build_identity.rs");
}

/// The Cargo version, `X.Y.Z` or `X.Y.Z-dev` (what `capabilities` reports as `version`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `X.Y.Z[-dev][+<sha8>[.dirty]]`: what `syscribe --version` prints and every recorded tool version carries.
pub const FULL_VERSION: &str = env!("SYSCRIBE_FULL_VERSION");

/// [`FULL_VERSION`], as a function for call sites that want one.
pub fn full_version() -> &'static str {
    FULL_VERSION
}

/// The commit (40 hex digits), when known.
pub fn commit() -> Option<&'static str> {
    Some(env!("SYSCRIBE_BUILD_SHA")).filter(|s| !s.is_empty())
}

/// Whether tracked files differed from the commit at build time; `None` when the source cannot tell.
pub fn dirty() -> Option<bool> {
    match env!("SYSCRIBE_BUILD_DIRTY") {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// `git`, `env`, `cargo-vcs-info`, `archive` or `unknown`.
pub fn source() -> &'static str {
    env!("SYSCRIBE_BUILD_SOURCE")
}

/// A release build: no pre-release identifier, and not built from a modified tree.
pub fn is_release() -> bool {
    !VERSION.contains('-') && dirty() != Some(true)
}

/// The `build` object of `capabilities --json`.
pub fn json() -> serde_json::Value {
    serde_json::json!({ "commit": commit(), "dirty": dirty(), "release": is_release(), "source": source() })
}
