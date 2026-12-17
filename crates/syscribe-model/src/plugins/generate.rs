//! Generator plugins (REQ-TRS-PLUGIN-002/003, `ADR-SYS-GEN-001`): an external program turns model
//! elements into files, Syscribe writes them and records a manifest, and a drift check tells whether
//! they still match the model.
//!
//! A generator is a `[plugins.<alias>]` entry with `kind = "generator"`; it is spawned like every other
//! stdio plugin ([`super::runtime::invoke_raw`]). Syscribe writes one request to its stdin and reads one
//! response from its stdout:
//!
//! ```json
//! {"protocolVersion":1,"alias":"aidl-stub","modelRoot":"/abs/model","outDir":"/abs/out",
//!  "config":"CONF-X","exportSchemaVersion":"1.0","elements":[...],"effectiveParameters":[...]}
//! {"files":[{"path":"com/x/IFoo.aidl","content":"...","sources":["Interfaces::IFoo"]}],"diagnostics":[]}
//! ```
//!
//! This module holds what does not depend on the CLI: the response check (paths stay inside the output
//! directory, sources name elements that were sent), the manifest (`<out>/.syscribe-generated.json`), the
//! drift found from the manifest alone, and the opt-in `W554` findings for `validate`. Building the request
//! from the export and writing the files is the `generate` command's job.

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::config::PluginEntry;
use crate::element::RawElement;

/// The protocol version written in every request.
pub const PROTOCOL_VERSION: u32 = 1;

/// The manifest's file name, inside the output directory.
pub const MANIFEST: &str = ".syscribe-generated.json";

/// The manifest's own schema version.
pub const MANIFEST_SCHEMA: u32 = 1;

/// The request written to a generator's stdin.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest<'a> {
    pub protocol_version: u32,
    pub alias: &'a str,
    /// Absolute path of the model root.
    pub model_root: String,
    /// Absolute path of the output directory (the plugin must not write there itself).
    pub out_dir: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<&'a str>,
    /// `schemaVersion` of the `export` element objects in `elements`.
    pub export_schema_version: &'a str,
    /// The element objects of `export --resolved`, projected onto `config` when one is given.
    pub elements: Vec<serde_json::Value>,
    /// The configuration's effective parameters (as `export --resolved --config` gives them).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_parameters: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    files: Vec<RawFile>,
    #[serde(default)]
    diagnostics: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    path: String,
    content: String,
    #[serde(default)]
    sources: Vec<String>,
}

/// One file a generator returned, its path checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    /// Relative to the output directory, `/`-separated.
    pub path: String,
    pub content: String,
    /// Element ids or qualified names, as the generator wrote them.
    pub sources: Vec<String>,
}

/// A generator's response, checked.
#[derive(Debug)]
pub struct GeneratorOutput {
    /// Sorted by path.
    pub files: Vec<GeneratedFile>,
    pub diagnostics: Vec<String>,
}

/// Why `path` may not be written under the output directory, if it may not: it must be relative, made of
/// plain segments (no `.`, `..` or empty segment), contain no backslash or NUL, and not be the manifest.
pub fn check_rel_path(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("an empty path".to_string());
    }
    if path.contains('\\') || path.contains('\0') {
        return Err(format!("'{path}' contains a backslash or NUL; use '/'-separated relative paths"));
    }
    if path.starts_with('/') || Path::new(path).is_absolute() {
        return Err(format!("'{path}' is absolute; paths are relative to the output directory"));
    }
    if path.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..") {
        return Err(format!("'{path}' has an empty, '.' or '..' segment; it must stay inside the output directory"));
    }
    if !Path::new(path).components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!("'{path}' does not stay inside the output directory"));
    }
    if path == MANIFEST {
        return Err(format!("'{path}' is the manifest Syscribe writes"));
    }
    Ok(())
}

/// Parse and check a generator's stdout. Every path is checked with [`check_rel_path`] and must be unique;
/// any problem rejects the whole response.
pub fn parse_envelope(alias: &str, raw: &str) -> Result<GeneratorOutput, String> {
    let value: serde_json::Value = serde_json::from_str(raw.trim()).map_err(|e| format!("generator '{alias}' wrote an invalid response (not JSON): {e}"))?;
    if !value.is_object() {
        return Err(format!("generator '{alias}' wrote an invalid response: expected one JSON object {{\"files\": [...]}}"));
    }
    let env: Envelope = serde_json::from_value(value).map_err(|e| format!("generator '{alias}' wrote an invalid response (expected {{\"files\": [{{\"path\", \"content\", \"sources\"}}], \"diagnostics\": [...]}}): {e}"))?;
    let mut seen = BTreeSet::new();
    let mut files = Vec::with_capacity(env.files.len());
    for f in env.files {
        check_rel_path(&f.path).map_err(|e| format!("generator '{alias}' returned a path Syscribe refuses to write: {e}"))?;
        if !seen.insert(f.path.clone()) {
            return Err(format!("generator '{alias}' returned '{}' twice", f.path));
        }
        files.push(GeneratedFile { path: f.path, content: f.content, sources: f.sources });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let diagnostics = env
        .diagnostics
        .iter()
        .map(|d| match d {
            serde_json::Value::String(s) => s.clone(),
            other => other.get("message").and_then(|m| m.as_str()).map(String::from).unwrap_or_else(|| other.to_string()),
        })
        .collect();
    Ok(GeneratorOutput { files, diagnostics })
}

// ── Manifest ─────────────────────────────────────────────────────────────────────────────────────────

/// `<out>/.syscribe-generated.json`: what was generated, from what, by which generator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema_version: u32,
    /// The `[plugins.<alias>]` alias.
    pub generator: String,
    pub protocol_version: u32,
    /// The `--config` the files were generated for, as given; `null` for the whole model.
    pub config: Option<String>,
    /// Sorted by path.
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    pub path: String,
    /// `blake3:<hex>` of the bytes written.
    pub content_hash: String,
    pub sources: Vec<ManifestSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestSource {
    /// The reference as the generator wrote it.
    #[serde(rename = "ref")]
    pub reference: String,
    pub qname: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The element's suspect projection hash (`suspect::projection_hash`) at generation time.
    pub projection_hash: String,
}

/// Element lookup by stable id, then qualified name.
struct Index<'a> {
    by_id: HashMap<&'a str, &'a RawElement>,
    by_qname: HashMap<&'a str, &'a RawElement>,
}

impl<'a> Index<'a> {
    fn new(elements: &'a [RawElement]) -> Self {
        let mut by_id = HashMap::new();
        let mut by_qname = HashMap::new();
        for e in elements {
            if let Some(id) = e.frontmatter.id.as_deref() {
                by_id.entry(id).or_insert(e);
            }
            by_qname.entry(e.qualified_name.as_str()).or_insert(e);
        }
        Index { by_id, by_qname }
    }

    fn get(&self, r: &str) -> Option<&'a RawElement> {
        self.by_id.get(r).or_else(|| self.by_qname.get(r)).copied()
    }

    /// A recorded source: by its id when it had one (it survives a move), else by qualified name.
    fn recorded(&self, s: &ManifestSource) -> Option<&'a RawElement> {
        s.id.as_deref().and_then(|id| self.by_id.get(id).copied()).or_else(|| self.by_qname.get(s.qname.as_str()).copied())
    }
}

/// The content hash recorded for a generated file.
pub fn content_hash(content: &[u8]) -> String {
    crate::fsio::content_hash(content)
}

/// The manifest for `files`, generated from `view` (the elements sent to the generator). A source that
/// names no element of `view` is an error naming the file.
pub fn build_manifest(alias: &str, config: Option<&str>, files: &[GeneratedFile], view: &[RawElement]) -> Result<Manifest, String> {
    let index = Index::new(view);
    let mut out = Vec::with_capacity(files.len());
    for f in files {
        let mut sources = Vec::with_capacity(f.sources.len());
        for r in &f.sources {
            let Some(e) = index.get(r) else {
                return Err(format!("generator '{alias}' lists source '{r}' for '{}', which names no element it was sent", f.path));
            };
            sources.push(ManifestSource {
                reference: r.clone(),
                qname: e.qualified_name.clone(),
                id: e.frontmatter.id.clone(),
                projection_hash: crate::suspect::projection_hash(e),
            });
        }
        out.push(ManifestFile { path: f.path.clone(), content_hash: content_hash(f.content.as_bytes()), sources });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Manifest { schema_version: MANIFEST_SCHEMA, generator: alias.to_string(), protocol_version: PROTOCOL_VERSION, config: config.map(String::from), files: out })
}

/// The manifest as written: pretty JSON with a trailing newline (no timestamp, so an unchanged
/// generation writes the same bytes).
pub fn manifest_text(m: &Manifest) -> String {
    let mut t = serde_json::to_string_pretty(m).unwrap_or_default();
    t.push('\n');
    t
}

/// The manifest in `out_dir`: `Ok(None)` when there is none, an error when it cannot be read or parsed.
pub fn read_manifest(out_dir: &Path) -> Result<Option<Manifest>, String> {
    let path = out_dir.join(MANIFEST);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    serde_json::from_str(&text).map(Some).map_err(|e| format!("{} is not a generator manifest: {e}", path.display()))
}

/// The output directory of a generator: `--out` when given, else the entry's `out`, else
/// `generated/<alias>`; relative paths resolve against the model root (`--out` against the working
/// directory, like every other path on the command line).
pub fn out_dir(model_root: &Path, alias: &str, entry: &PluginEntry, flag: Option<&str>) -> PathBuf {
    clean(&match flag {
        Some(f) => PathBuf::from(f),
        None => match entry.out.as_deref() {
            Some(o) if Path::new(o).is_absolute() => PathBuf::from(o),
            Some(o) => model_root.join(o),
            None => model_root.join("generated").join(alias),
        },
    })
}

/// `p` with `.` dropped and each `..` that follows a plain segment folded into it, lexically (no file
/// need exist): `model/../generated` is `generated`. A leading `..` is kept.
fn clean(p: &Path) -> PathBuf {
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.last(), Some(Component::Normal(_))) => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    if out.is_empty() {
        return PathBuf::from(".");
    }
    out.iter().collect()
}

/// The elements a generation with `config` sees: the model projected onto the configuration, or the whole
/// model when there is none (or the model has no feature model).
pub fn view_for(elements: &[RawElement], config: Option<&str>) -> Result<Option<Vec<RawElement>>, String> {
    use crate::projection::{project, resolve_config_flag, SelectionOutcome};
    match config {
        None => Ok(None),
        Some(c) => match resolve_config_flag(elements, c) {
            SelectionOutcome::Dormant => Ok(None),
            SelectionOutcome::Resolved(sel) => Ok(Some(project(elements, &sel))),
            SelectionOutcome::Error(m) => Err(m),
        },
    }
}

/// One way the files under an output directory no longer match their manifest or the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drift {
    /// The file's content hash differs from the recorded one: edited by hand.
    Edited { path: String },
    /// The file the manifest names is not on disk.
    Missing { path: String },
    /// A source element changed since generation.
    SourceChanged { path: String, source: String },
    /// A source element no longer exists.
    SourceGone { path: String, source: String },
}

impl Drift {
    /// The generated file this is about (relative to the output directory).
    pub fn path(&self) -> &str {
        match self {
            Drift::Edited { path } | Drift::Missing { path } | Drift::SourceChanged { path, .. } | Drift::SourceGone { path, .. } => path,
        }
    }

    /// One line describing the problem, with the file shown as `shown`.
    pub fn describe(&self, shown: &str) -> String {
        let label = match self {
            Drift::Edited { .. } => "edited",
            Drift::Missing { .. } => "missing",
            _ => "stale",
        };
        format!("{label}: {shown} — {}", self.reason())
    }

    /// Why the file is reported, without naming it.
    pub fn reason(&self) -> String {
        match self {
            Drift::Edited { .. } => "differs from what was generated (a hand edit); move the change into the model or the generator and regenerate".to_string(),
            Drift::Missing { .. } => "was generated but is not on disk".to_string(),
            Drift::SourceChanged { source, .. } => format!("source {source} changed since it was generated"),
            Drift::SourceGone { source, .. } => format!("source {source} no longer exists"),
        }
    }
}

/// The drift the manifest alone shows: each recorded file edited or missing, each recorded source changed
/// or gone in `view` (the model as the generation saw it: projected onto the manifest's config).
pub fn recorded_drift(out_dir: &Path, manifest: &Manifest, view: &[RawElement]) -> Vec<Drift> {
    let index = Index::new(view);
    let mut out = Vec::new();
    for f in &manifest.files {
        if check_rel_path(&f.path).is_err() {
            continue; // never read outside the directory on a tampered manifest
        }
        match std::fs::read(out_dir.join(&f.path)) {
            Ok(bytes) if content_hash(&bytes) == f.content_hash => {}
            Ok(_) => out.push(Drift::Edited { path: f.path.clone() }),
            Err(_) => out.push(Drift::Missing { path: f.path.clone() }),
        }
        for s in &f.sources {
            let label = s.id.clone().unwrap_or_else(|| s.qname.clone());
            match index.recorded(s) {
                None => out.push(Drift::SourceGone { path: f.path.clone(), source: label }),
                Some(e) if crate::suspect::projection_hash(e) != s.projection_hash => out.push(Drift::SourceChanged { path: f.path.clone(), source: label }),
                Some(_) => {}
            }
        }
    }
    out
}

/// `validate`'s opt-in drift findings (`W554`, REQ-TRS-PLUGIN-003), as `(code, file, message)`: for each
/// generator entry with `validate = true`, the drift its manifest records. The generator is never run.
/// A projected validation (`--config`) drops them: its element set is not the one a manifest records.
pub fn validate_findings(model_root: &Path, elements: &[RawElement], plugins: &std::collections::BTreeMap<String, PluginEntry>) -> Vec<(&'static str, String, String)> {
    let mut out = Vec::new();
    for (alias, entry) in plugins.iter().filter(|(_, e)| e.is_generator() && e.validate) {
        let dir = out_dir(model_root, alias, entry, None);
        let cfg_file = model_root.join(".syscribe.toml").display().to_string();
        let manifest = match read_manifest(&dir) {
            Ok(Some(m)) => m,
            Ok(None) => {
                out.push(("W554", cfg_file, format!("generator '{alias}': no {MANIFEST} in {} — run `syscribe generate {alias}`", dir.display())));
                continue;
            }
            Err(e) => {
                out.push(("W554", cfg_file, format!("generator '{alias}': {e}")));
                continue;
            }
        };
        let projected_view = match view_for(elements, manifest.config.as_deref()) {
            Ok(v) => v,
            Err(e) => {
                out.push(("W554", cfg_file, format!("generator '{alias}': the recorded config: {e}")));
                continue;
            }
        };
        let view = projected_view.as_deref().unwrap_or(elements);
        for d in recorded_drift(&dir, &manifest, view) {
            let shown = dir.join(d.path()).display().to_string();
            out.push(("W554", shown, format!("generated by '{alias}': {} — `syscribe generate {alias}` regenerates it", d.reason())));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elem(qname: &str, yaml: &str, body: &str) -> RawElement {
        RawElement {
            qualified_name: qname.to_string(),
            file_path: format!("{qname}.md"),
            frontmatter: serde_yaml::from_str(yaml).unwrap(),
            doc: body.to_string(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: vec![],
            locale_docs: Default::default(),
            about_notes: Vec::new(),
            imported: None,
        }
    }

    #[test]
    fn paths_must_stay_inside() {
        for ok in ["a.aidl", "com/x/IFoo.aidl", ".hidden", "a..b"] {
            assert!(check_rel_path(ok).is_ok(), "{ok}");
        }
        for bad in ["", "/etc/passwd", "../x", "a/../../x", "a//b", "./a", "a/.", "a\\b", MANIFEST, "a/"] {
            assert!(check_rel_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn envelope_is_checked_as_a_whole() {
        let ok = parse_envelope("g", r#"{"files":[{"path":"b","content":"2"},{"path":"a","content":"1","sources":["X"]}],"diagnostics":["hi",{"message":"m"}]}"#).unwrap();
        assert_eq!(ok.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(ok.diagnostics, ["hi", "m"]);
        assert!(parse_envelope("g", "[]").is_err());
        assert!(parse_envelope("g", "{}").is_err(), "files is required");
        assert!(parse_envelope("g", r#"{"files":[],"extra":1}"#).is_err());
        assert!(parse_envelope("g", r#"{"files":[{"path":"a","content":"","bogus":1}]}"#).is_err());
        assert!(parse_envelope("g", r#"{"files":[{"path":"a","content":""},{"path":"a","content":""}]}"#).is_err());
        assert!(parse_envelope("g", r#"{"files":[{"path":"../a","content":""}]}"#).unwrap_err().contains("refuses"));
    }

    #[test]
    fn manifest_records_sources_and_detects_changes() {
        let dir = std::env::temp_dir().join(format!("syscribe-gen-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let view = vec![elem("P::I", "type: InterfaceDef\nname: I\n", "doc"), elem("P::R", "type: Requirement\nid: REQ-X-001\nname: r\nstatus: draft\n", "")];
        let files = vec![GeneratedFile { path: "I.aidl".into(), content: "x".into(), sources: vec!["P::I".into(), "REQ-X-001".into()] }];
        let m = build_manifest("g", None, &files, &view).unwrap();
        assert_eq!(m.files[0].sources[1].id.as_deref(), Some("REQ-X-001"));
        assert!(build_manifest("g", None, &[GeneratedFile { path: "a".into(), content: String::new(), sources: vec!["Nope".into()] }], &view).is_err());
        std::fs::write(dir.join("I.aidl"), "x").unwrap();
        assert!(recorded_drift(&dir, &m, &view).is_empty());
        // an editorial field does not count
        let tagged = vec![elem("P::I", "type: InterfaceDef\nname: I\nextRef: \"DNG:1\"\n", "doc"), view[1].clone()];
        assert!(recorded_drift(&dir, &m, &tagged).is_empty());
        let changed = vec![elem("P::I", "type: InterfaceDef\nname: I\n", "other doc"), view[1].clone()];
        assert_eq!(recorded_drift(&dir, &m, &changed), vec![Drift::SourceChanged { path: "I.aidl".into(), source: "P::I".into() }]);
        assert_eq!(recorded_drift(&dir, &m, &view[..1]), vec![Drift::SourceGone { path: "I.aidl".into(), source: "REQ-X-001".into() }]);
        std::fs::write(dir.join("I.aidl"), "y").unwrap();
        assert_eq!(recorded_drift(&dir, &m, &view), vec![Drift::Edited { path: "I.aidl".into() }]);
        std::fs::remove_file(dir.join("I.aidl")).unwrap();
        assert_eq!(recorded_drift(&dir, &m, &view), vec![Drift::Missing { path: "I.aidl".into() }]);
        // round trip through the file
        std::fs::write(dir.join(MANIFEST), manifest_text(&m)).unwrap();
        assert_eq!(read_manifest(&dir).unwrap(), Some(m));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
