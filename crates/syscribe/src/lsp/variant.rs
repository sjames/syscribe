//! Configuration (variant) awareness (GH #383, `REQ-TRS-LSP-025`..`029`).
//!
//! The client selects a product with the setting `syscribe.configuration` (an initialization
//! option, and live through `workspace/didChangeConfiguration`). With one selected, diagnostics are
//! the findings of the projected model, as `validate --config` reports them
//! (`projection::validate_projected`, with the `W019`/`E226` escaping references), computed over
//! the same overlay of unsaved buffers as the whole-model pass. A document whose elements are not
//! part of the projection gets one informational diagnostic tagged `Unnecessary` instead of its
//! findings. Hover and the activation lens say whether the element is active in the selection and
//! why (`why-active`). Nothing here re-implements the projection: selection resolution is
//! `resolve_config_flag`, the active set `project_raw`, the explanation `why_active`.
//!
//! With no configuration selected none of this runs, and the server answers as before.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use tower_lsp::lsp_types::*;

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::projection::{self, Selection, SelectionOutcome};
use syscribe_model::validator::Finding;
use syscribe_model::variability;

use super::store::LspStore;

/// The `configuration` key of an `initializationOptions` or `didChangeConfiguration` settings
/// object, at the top level or under `syscribe`: `Some(None)` when it is set to nothing (an empty
/// string or `null`, the whole model), `None` when the object does not carry it.
pub(super) fn setting(v: Option<&serde_json::Value>) -> Option<Option<String>> {
    let v = v?;
    let raw = v.get("syscribe").and_then(|s| s.get("configuration")).or_else(|| v.get("configuration"))?;
    Some(match raw {
        serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    })
}

/// What a `syscribe.configuration` value selects in a model.
pub(super) enum Lens {
    /// The whole model: a stored Configuration in a model with no feature model (as `validate
    /// --config` does).
    Whole,
    /// A projection onto `sel`, shown as `label` (the Configuration's id, or the value as given).
    Projected { label: String, sel: Selection },
    /// The value names nothing: the message of `validate --config`. The whole model is shown.
    Unresolved(String),
}

/// Resolve `arg` as `validate --config` does. Records the resolved Configuration for this thread
/// (`projection::current_config`), so a projection that follows must run on the same thread.
pub(super) fn resolve(elements: &[RawElement], arg: &str) -> Lens {
    match projection::resolve_config_flag(elements, arg) {
        SelectionOutcome::Dormant => Lens::Whole,
        SelectionOutcome::Error(m) => Lens::Unresolved(m),
        SelectionOutcome::Resolved(sel) => {
            let label = projection::current_config()
                .and_then(|q| elements.iter().find(|e| e.qualified_name == q))
                .and_then(|c| c.frontmatter.id.clone())
                .unwrap_or_else(|| arg.to_string());
            Lens::Projected { label, sel }
        }
    }
}

/// Which elements are part of a projection.
pub(super) struct View {
    pub label: String,
    /// The selection, canonical (feature qualified names).
    pub sel: Selection,
    /// The qualified names of the projected (active) elements.
    active: HashSet<String>,
    pkg: HashMap<String, serde_yaml::Value>,
    alias: HashMap<String, String>,
}

/// Where an element stands in the selected configuration.
#[derive(Debug, PartialEq)]
pub(super) enum State {
    Active,
    /// A stored Configuration other than the selected one: it is no product's element, so it keeps
    /// the findings of the whole model.
    OtherConfiguration,
    /// Not part of the projection, with the reason.
    Inactive(String),
}

impl View {
    pub(super) fn new(elements: &[RawElement], label: String, sel: &Selection) -> View {
        let alias = variability::feature_id_to_qname(elements);
        let sel = variability::canon_selection(sel, &alias);
        let active = projection::project_raw(elements, &sel).into_iter().map(|e| e.qualified_name).collect();
        View { label, sel, active, pkg: variability::package_conditions(elements), alias }
    }

    pub(super) fn state(&self, elements: &[RawElement], elem: &RawElement) -> State {
        if elem.frontmatter.element_type == Some(ElementType::Configuration) {
            // `validate --config` keeps the Configurations whose selection is this one (GH #245).
            return if projection::canonical_selection(elements, elem) == self.sel { State::Active } else { State::OtherConfiguration };
        }
        if self.active.contains(&elem.qualified_name) {
            return State::Active;
        }
        State::Inactive(self.reason(elem))
    }

    /// Why `elem` is not part of the projection.
    fn reason(&self, elem: &RawElement) -> String {
        let gated_off = !projection::is_active_canon(elem, &self.sel, &self.pkg, &self.alias);
        match variability::effective_applies_when(elem, &self.pkg) {
            Some((aw, owner)) if gated_off => match owner {
                Some(p) => format!("`appliesWhen: {}` (from package `{p}`)", aw_text(&aw)),
                None => format!("`appliesWhen: {}`", aw_text(&aw)),
            },
            _ => match elem.frontmatter.element_type {
                Some(ElementType::TestPlan) => "the TestPlan's `configurations:` name other Configurations".to_string(),
                Some(ElementType::Allocation) => "an end of the Allocation is not active".to_string(),
                _ => "it is not part of the projection".to_string(),
            },
        }
    }

    /// The message of the inactive hint.
    pub(super) fn inactive_message(&self, reason: &str) -> String {
        format!("not active in {}: {reason}", self.label)
    }
}

/// An `appliesWhen:` value on one line.
fn aw_text(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::String(s) => s.clone(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// The findings of one diagnostics pass with a configuration selected.
pub(super) enum Pass {
    /// The whole model's findings (no projection: a dormant or unresolved selection, reported
    /// once when it is set).
    Whole { findings: Vec<Finding> },
    /// The projected findings, the inactive hints and the findings of other Configurations' files.
    Projected {
        /// The selected Configuration's label (its id, or the value as given).
        label: String,
        findings: Vec<Finding>,
        /// File → the inactive hint's message.
        inactive: HashMap<String, String>,
        /// File → its whole-model findings (another Configuration's file).
        other: HashMap<String, Vec<Finding>>,
    },
}

/// Validate `elements` (the model with the unsaved buffers laid over it, GH #382) in the lens of
/// `arg`; `files` are the open documents' keys, the only ones classified.
/// `dirty` is the overlay `elements` were spliced with: the findings come from the store's
/// incremental revalidation (GH #429), which memoizes them per overlay and selection.
pub(super) fn pass(store: &LspStore, elements: &[RawElement], dirty: &[(PathBuf, String)], arg: &str, files: &[String]) -> Pass {
    let whole = || store.revalidator().findings(&store.elements, &store.config, dirty).as_ref().clone();
    let (label, sel) = match resolve(elements, arg) {
        Lens::Whole | Lens::Unresolved(_) => return Pass::Whole { findings: whole() },
        Lens::Projected { label, sel } => (label, sel),
    };
    let findings = store.revalidator().projected_findings(&store.elements, &store.config, dirty, &sel).as_ref().clone();
    let view = View::new(elements, label, &sel);
    let mut inactive = HashMap::new();
    let mut other_files: HashSet<&str> = HashSet::new();
    for file in files {
        let own: Vec<&RawElement> = elements.iter().filter(|e| &e.file_path == file).collect();
        if own.is_empty() {
            continue;
        }
        let states: Vec<State> = own.iter().map(|e| view.state(elements, e)).collect();
        if states.iter().any(|s| *s == State::Active) {
            continue;
        }
        if states.iter().all(|s| *s == State::OtherConfiguration) {
            other_files.insert(file.as_str());
            continue;
        }
        if let Some(State::Inactive(reason)) = states.into_iter().find(|s| matches!(s, State::Inactive(_))) {
            inactive.insert(file.clone(), view.inactive_message(&reason));
        }
    }
    let mut other: HashMap<String, Vec<Finding>> = HashMap::new();
    if !other_files.is_empty() {
        for f in whole() {
            if other_files.contains(f.file.as_str()) {
                other.entry(f.file.clone()).or_default().push(f);
            }
        }
    }
    Pass::Projected { label: view.label.clone(), findings, inactive, other }
}

/// The hint published, alone, for a document that is not part of the projection: informational,
/// tagged `Unnecessary` so editors grey the document, over the whole of its text.
pub(super) fn inactive_diagnostic(message: &str, text: Option<&str>, label: &str) -> Diagnostic {
    let lines = text.map(|t| t.lines().count()).unwrap_or(1).max(1) as u32;
    Diagnostic {
        range: Range::new(Position::new(0, 0), Position::new(lines, 0)),
        severity: Some(DiagnosticSeverity::INFORMATION),
        code: None,
        code_description: None,
        source: Some("syscribe".to_string()),
        message: message.to_string(),
        related_information: None,
        tags: Some(vec![DiagnosticTag::UNNECESSARY]),
        data: Some(serde_json::json!({ "inactiveIn": label })),
    }
}

/// True for the hint of [`inactive_diagnostic`].
pub(super) fn is_inactive_hint(d: &Diagnostic) -> bool {
    d.data.as_ref().is_some_and(|v| v.get("inactiveIn").is_some())
}

/// The hover section for `elem` in the selection: active or not, and why (`why-active`).
pub(super) fn hover_section(view: &View, elements: &[RawElement], elem: &RawElement) -> String {
    let label = &view.label;
    let state = view.state(elements, elem);
    if state == State::OtherConfiguration {
        return format!("**Not the selected configuration** (`{label}` is): validated with the whole model");
    }
    let why = crate::mcp::variability::why_active(elements, elem, label);
    let aw = why.get("effectiveAppliesWhen").and_then(|v| v.as_str());
    let mut s = match (&state, aw) {
        (State::Active, None) => format!("**Active in `{label}`**: no `appliesWhen`"),
        (State::Active, Some(aw)) => format!("**Active in `{label}`**: `appliesWhen: {aw}`"),
        (State::Inactive(reason), _) => format!("**Not active in `{label}`**: {reason}"),
        (State::OtherConfiguration, _) => unreachable!(),
    };
    if let Some(src) = why.get("source").and_then(|v| v.as_str()).and_then(|s| s.strip_prefix("inherited:")) {
        if matches!(state, State::Active) {
            s.push_str(&format!(" (from package `{src}`)"));
        }
    }
    let features: Vec<String> = why
        .get("referencedFeatures")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|f| f.as_str().map(String::from)).collect())
        .unwrap_or_default();
    for f in features {
        let on = view.sel.get(&f).copied().unwrap_or(false);
        s.push_str(&format!("\n- `{f}`: {}", if on { "selected" } else { "not selected" }));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_reads_both_shapes_and_an_empty_value_clears_it() {
        assert_eq!(setting(None), None);
        assert_eq!(setting(Some(&serde_json::json!({"validateOnType": true}))), None);
        assert_eq!(setting(Some(&serde_json::json!({"configuration": "CONF-X"}))), Some(Some("CONF-X".to_string())));
        assert_eq!(setting(Some(&serde_json::json!({"syscribe": {"configuration": " CONF-Y "}}))), Some(Some("CONF-Y".to_string())));
        assert_eq!(setting(Some(&serde_json::json!({"syscribe": {"configuration": ""}}))), Some(None));
        assert_eq!(setting(Some(&serde_json::json!({"configuration": null}))), Some(None));
    }

    /// The projected pass over the test fixture: the satellite requirement is gated off by the LoRa
    /// configuration, and its file gets the hint instead of its findings.
    #[test]
    fn a_gated_off_file_is_inactive_and_the_findings_are_those_of_validate_config() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/model");
        let store = LspStore::load(&root).expect("load");
        let sat = store.elements.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-FXSAT-001")).unwrap().file_path.clone();
        let base = store.elements.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-FX-001")).unwrap().file_path.clone();
        let Pass::Projected { findings, inactive, other, .. } = pass(&store, &store.elements, &[], "CONF-FX-001", &[sat.clone(), base.clone()]) else {
            panic!("a projection")
        };
        assert_eq!(inactive.get(&sat).map(String::as_str), Some("not active in CONF-FX-001: `appliesWhen: Features::Link::Sat`"));
        assert!(!inactive.contains_key(&base));
        assert!(other.is_empty());
        let SelectionOutcome::Resolved(sel) = projection::resolve_config_flag(&store.elements, "CONF-FX-001") else { panic!() };
        let key = |fs: &[Finding]| fs.iter().map(|f| (f.code, f.file.clone(), f.message.clone())).collect::<Vec<_>>();
        assert_eq!(key(&findings), key(&projection::validate_projected(&store.elements, &store.config, &sel)));
        assert!(matches!(pass(&store, &store.elements, &[], "CONF-NOPE", &[]), Pass::Whole { .. }));
    }
}
