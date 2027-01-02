//! Configuration projection — the `--config` lens (REQ-TRS-PROJ-001..003).
//!
//! Projects the 150% model onto one configuration (the 100% model) by keeping
//! only the elements whose `appliesWhen` holds for that configuration's
//! selection. A projection is itself a valid model, so the lens is implemented
//! as *filter, then reuse* the existing validator/queries. With no `FeatureDef`
//! the library-level [`resolve_selection`] is dormant (a no-op, as a stored
//! `Baseline` scope needs); a user-supplied `--config` flag goes through
//! [`resolve_config_flag`], which makes it a usage error unless the argument
//! names a stored `Configuration`.

use std::collections::{BTreeMap, HashSet};

use crate::config::ValidateConfig;
use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use crate::validator::{self, Finding, Severity};
use crate::variability;

/// A concrete feature selection: feature qualified name -> selected.
pub type Selection = BTreeMap<String, bool>;

fn err(code: &'static str, file: &str, msg: String) -> Finding {
    Finding { code, file: file.to_string(), message: msg, severity: Severity::Error }
}
fn warn(code: &'static str, file: &str, msg: String) -> Finding {
    Finding { code, file: file.to_string(), message: msg, severity: Severity::Warning }
}

fn has_feature_model(elements: &[RawElement]) -> bool {
    elements
        .iter()
        .any(|e| e.frontmatter.element_type.as_ref() == Some(&ElementType::FeatureDef))
}

/// Outcome of resolving a `--config` argument.
pub enum SelectionOutcome {
    /// No feature model present — the lens is inert (caller uses the full model).
    Dormant,
    /// A resolved concrete selection.
    Resolved(Selection),
    /// The argument did not resolve (with a message).
    Error(String),
}

thread_local! {
    /// The stored `Configuration` the last `resolve_selection` on this thread resolved to.
    /// A `Selection` is only the feature map, so two configurations that select the same
    /// features but bind different parameters cannot be told apart from it; `project` uses this
    /// (guarded by an equality check against the selection) to pick the right `parameterBindings`
    /// for `{{Feature.param}}` placeholders (GH #265). A proper variant type would replace it.
    static CURRENT_CONFIG: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The qualified name of the stored Configuration the last `resolve_selection` on this thread
/// resolved to, if the most recent resolution was a stored Configuration.
pub fn current_config() -> Option<String> {
    CURRENT_CONFIG.with(|c| c.borrow().clone())
}

/// Record the stored Configuration a caller is about to project, as `resolve_selection` does, for a caller that walks
/// Configurations itself (`validate --all-configs`): Configurations that select the same features differ only in their
/// bindings, which the selection alone cannot tell apart.
pub fn set_current_config(qname: Option<String>) {
    CURRENT_CONFIG.with(|c| *c.borrow_mut() = qname);
}

/// Resolve a `--config` argument into a concrete selection. Accepts a stored
/// `Configuration` (by id or qualified name) or an ad-hoc comma-separated set of
/// `FeatureDef` qualified names (listed = selected, all others deselected).
pub fn resolve_selection(elements: &[RawElement], arg: &str) -> SelectionOutcome {
    CURRENT_CONFIG.with(|c| *c.borrow_mut() = None);
    if !has_feature_model(elements) {
        return SelectionOutcome::Dormant;
    }
    // 1. A stored Configuration (id or qualified name).
    if let Some(cfg) = elements.iter().find(|e| {
        e.frontmatter.element_type.as_ref() == Some(&ElementType::Configuration)
            && (e.frontmatter.id.as_deref() == Some(arg) || e.qualified_name == arg)
    }) {
        CURRENT_CONFIG.with(|c| *c.borrow_mut() = Some(cfg.qualified_name.clone()));
        return SelectionOutcome::Resolved(cfg.frontmatter.feature_selections());
    }
    // 2. An ad-hoc feature set — each token is a FeatureDef qualified name or its
    //    FEAT-* stable id (REQ-TRS-ID-006); ids are normalized to the qname.
    let feature_defs: HashSet<&str> = elements
        .iter()
        .filter(|e| e.frontmatter.element_type.as_ref() == Some(&ElementType::FeatureDef))
        .map(|e| e.qualified_name.as_str())
        .collect();
    let alias = variability::feature_id_to_qname(elements);
    let tokens: Vec<&str> = arg.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let canon: Vec<String> = tokens.iter().map(|t| variability::canon_feature_ref(t, &alias)).collect();
    if !canon.is_empty() && canon.iter().all(|t| feature_defs.contains(t.as_str())) {
        let mut sel = Selection::new();
        for t in canon {
            sel.insert(t, true);
        }
        return SelectionOutcome::Resolved(sel);
    }
    SelectionOutcome::Error(format!(
        "--config '{}' is neither a known Configuration nor a set of FeatureDef qualified names",
        arg
    ))
}

/// Resolve a user-supplied `--config` flag (CLI) or `config` argument (MCP).
///
/// Same as [`resolve_selection`], except on a model with no feature model
/// (REQ-TRS-PROJ-001): an argument naming a stored `Configuration` (id or
/// qname — e.g. a MagicGrid parametric variant, which needs no `FeatureDef`)
/// stays [`SelectionOutcome::Dormant`] (the caller uses the whole model), but
/// anything else is a usage error rather than a silent whole-model fallback that
/// would hide a mistyped or misdirected argument. A stored `Baseline`'s
/// `frozenScope.config` keeps using [`resolve_selection`] (REQ-TRS-BL-011).
pub fn resolve_config_flag(elements: &[RawElement], arg: &str) -> SelectionOutcome {
    match resolve_selection(elements, arg) {
        SelectionOutcome::Dormant => {
            let stored = elements.iter().any(|e| {
                e.frontmatter.element_type.as_ref() == Some(&ElementType::Configuration)
                    && (e.frontmatter.id.as_deref() == Some(arg) || e.qualified_name == arg)
            });
            if stored {
                SelectionOutcome::Dormant
            } else {
                SelectionOutcome::Error(format!(
                    "--config '{}': this model declares no feature model (no FeatureDef) and no Configuration named '{}'",
                    arg, arg
                ))
            }
        }
        other => other,
    }
}

/// Is this element active under the given selection, honouring the *effective*
/// condition (its own `appliesWhen`, else the nearest ancestor package's —
/// [`REQ-TRS-VAR-006`])? An element with no effective condition is always active;
/// a malformed `appliesWhen` (an E209 elsewhere) is treated as active here.
pub fn is_active(
    elem: &RawElement,
    sel: &Selection,
    pkg: &std::collections::HashMap<String, serde_yaml::Value>,
) -> bool {
    is_active_canon(elem, sel, pkg, &std::collections::HashMap::new())
}

/// As [`is_active`], but with a feature id→qname alias map so an `appliesWhen`
/// operand written as a `FEAT-*` id (REQ-TRS-ID-006) is normalized to the
/// FeatureDef's qualified name before evaluation. `sel` must already be in the
/// canonical (qname) key space — build it via [`canonical_selection`].
pub fn is_active_canon(
    elem: &RawElement,
    sel: &Selection,
    pkg: &std::collections::HashMap<String, serde_yaml::Value>,
    alias: &std::collections::HashMap<String, String>,
) -> bool {
    match variability::effective_applies_when(elem, pkg) {
        None => true,
        Some((aw, _)) => match variability::applies_when_expr(&aw) {
            Ok(Some(expr)) => {
                let expr = expr.canonicalize(&|q: &str| variability::canon_feature_ref(q, alias));
                expr.eval(&|q: &str| sel.get(q).copied().unwrap_or(false))
            }
            _ => true,
        },
    }
}

/// A `Configuration`'s selection canonicalized to qname keys, using the model's
/// feature id→qname alias map (REQ-TRS-ID-006).
pub fn canonical_selection(elements: &[RawElement], cfg: &RawElement) -> Selection {
    let alias = variability::feature_id_to_qname(elements);
    variability::canon_selection(&cfg.frontmatter.feature_selections(), &alias)
}

/// The projected (active) element set for a selection.
pub fn project(elements: &[RawElement], sel: &Selection) -> Vec<RawElement> {
    let sel = variability::canon_selection(sel, &variability::feature_id_to_qname(elements));
    let mut view = project_raw(elements, &sel);
    // Feature-parameter placeholders ({{Feature.param}}) take this variant's values (GH #265).
    crate::placeholders::substitute(&mut view, elements, &sel);
    view
}

/// A TestPlan bound to Configurations (and gated by no `appliesWhen` of its own) is a plan for those products only: it is
/// part of a projection when the projected selection is one of its bound configurations' (GH #314). Every other element
/// is not affected.
pub(crate) fn plan_bound_here(
    e: &RawElement,
    elements: &[RawElement],
    resolver: &Resolver,
    pkg: &std::collections::HashMap<String, serde_yaml::Value>,
    alias: &std::collections::HashMap<String, String>,
    sel: &Selection,
) -> bool {
    if !matches!(e.frontmatter.element_type, Some(ElementType::TestPlan)) || e.frontmatter.configurations.is_none() || variability::effective_applies_when(e, pkg).is_some() {
        return true;
    }
    let bound = crate::testplan::plan_configs(e, elements, resolver);
    let on = true_features(sel);
    bound.is_empty() || bound.iter().any(|c| true_features(&variability::canon_selection(&c.frontmatter.feature_selections(), alias)) == on)
}

fn true_features(sel: &Selection) -> std::collections::BTreeSet<String> {
    sel.iter().filter(|(_, v)| **v).map(|(k, _)| k.clone()).collect()
}

/// The projected (active) element set with placeholders left symbolic. Validation, suspect-link
/// and baseline checks use this: their recorded hashes were taken on the base model, so a
/// substituted body would read as drift (GH #265 review).
pub fn project_raw(elements: &[RawElement], sel: &Selection) -> Vec<RawElement> {
    project_raw_with(elements, sel, &Resolver::new(elements))
}

/// [`project_raw`] with the caller's resolver over `elements`.
fn project_raw_with(elements: &[RawElement], sel: &Selection, resolver: &Resolver) -> Vec<RawElement> {
    let pkg = variability::package_conditions(elements);
    let alias = variability::feature_id_to_qname(elements);
    let sel = variability::canon_selection(sel, &alias);
    // A staged Configuration leaves later-bound features open; an element whose `appliesWhen:`
    // they decide is retained rather than dropped (REQ-TRS-BT-031). Empty — and the original,
    // two-valued gate — for an unstaged Configuration or a model with no binding windows.
    let open = open_features_for(elements, &sel);
    let gate = |e: &RawElement| {
        if open.is_empty() {
            is_active_canon(e, &sel, &pkg, &alias)
        } else {
            crate::retention::state(e, &sel, &pkg, &alias, &open) != Some(false)
        }
    };
    let plan_bound_here = |e: &RawElement| plan_bound_here(e, elements, resolver, &pkg, &alias, &sel);
    let mut out: Vec<RawElement> =
        elements.iter().filter(|e| gate(e) && plan_bound_here(e) && !allocation_gated_off(e, elements, resolver, &gate)).cloned().collect();
    if !open.is_empty() {
        for e in out.iter_mut().filter(|e| crate::retention::state(e, &sel, &pkg, &alias, &open).is_none()) {
            e.frontmatter.variant_retained = true;
        }
    }
    // GH #493: a PlanningItem describes the project, not one product, so a `parent:`/`achieves:`/`blockedBy:`
    // reference to an element that exists but is gated out of this projection is not dangling. Note it, so
    // validation can tell it from a reference that resolves to nothing in the base model either.
    if out.len() < elements.len() && out.iter().any(|e| e.frontmatter.element_type == Some(ElementType::PlanningItem)) {
        let kept: HashSet<String> = out.iter().map(|e| e.qualified_name.clone()).collect();
        for e in out.iter_mut().filter(|e| e.frontmatter.element_type == Some(ElementType::PlanningItem)) {
            let fm = &e.frontmatter;
            let refs: Vec<String> = fm
                .parent
                .iter()
                .chain(fm.achieves.iter().flatten())
                .chain(fm.blocked_by.iter().flatten())
                .cloned()
                .collect();
            // A cited question (`PI-X#Q1`, GH #595) is gated out with its item.
            let gated: Vec<String> = refs
                .into_iter()
                .filter(|r| {
                    let key = crate::questions::cited(r).map_or(r.as_str(), |(item, _)| item);
                    resolver.resolve_ref(elements, key).is_some_and(|t| !kept.contains(&t.qualified_name))
                })
                .collect();
            e.frontmatter.gated_refs = gated;
        }
    }
    // A stereotype application with its own `appliesWhen:` is part of this product only where it holds
    // (REQ-TRS-META-025); the element stays either way.
    for e in out.iter_mut().filter(|e| e.frontmatter.metadata.is_some()) {
        drop_inactive_applications(e, &sel, &alias);
    }
    // Inline usages and connections with their own `appliesWhen:` are part of this product only where it holds
    // (GH #448), the same as a child element carrying the condition.
    for e in out.iter_mut() {
        drop_inactive_entries(e, &sel, &alias, &open);
    }
    out
}

/// The features still open for the stored staged Configuration whose selection is `sel`
/// (found as placeholders find theirs); empty when there is none or nothing declares a window.
fn open_features_for(elements: &[RawElement], sel: &Selection) -> HashSet<String> {
    let windowed = elements.iter().any(|e| {
        e.frontmatter.element_type.as_ref() == Some(&ElementType::FeatureDef) && e.frontmatter.binding_time.is_some()
    });
    if !windowed {
        return HashSet::new();
    }
    crate::placeholders::matching_config(elements, sel)
        .and_then(|cfg| elements.iter().position(|e| std::ptr::eq(e, cfg)))
        .map(|i| crate::staging::open_features(elements, i))
        .unwrap_or_default()
}

/// Whether an inline entry is kept in the projection onto `sel`: its own `appliesWhen:` does not fail.
fn entry_holds(entry: &serde_yaml::Value, sel: &Selection, alias: &std::collections::HashMap<String, String>, open: &HashSet<String>) -> bool {
    entry_truth(entry, sel, alias, open) != Some(false)
}

/// The truth of an inline entry's own `appliesWhen:` under `sel`: `Some(true)` with no condition, `None` while a
/// feature it names is still open at a staged Configuration or the condition is malformed (`E209` reports that).
fn entry_truth(entry: &serde_yaml::Value, sel: &Selection, alias: &std::collections::HashMap<String, String>, open: &HashSet<String>) -> Option<bool> {
    let Some(aw) = entry.as_mapping().and_then(|m| m.get("appliesWhen")).filter(|a| !a.is_null()) else { return Some(true) };
    match variability::applies_when_expr(aw) {
        Ok(Some(expr)) => {
            let expr = expr.canonicalize(&|q: &str| variability::canon_feature_ref(q, alias));
            // A feature a staged Configuration leaves open is undecided: keep the entry (as for elements).
            expr.eval_tri(&|q: &str| if open.contains(q) { None } else { Some(sel.get(q).copied().unwrap_or(false)) })
        }
        Ok(None) => Some(true),
        Err(_) => None,
    }
}

/// Where the `features:` entries of an element end up in a projection (GH #601, `REQ-TRS-VARVAL-007` #slot): the
/// knockout screen probes the projected entry in memory and edits the file's, so it needs both positions.
pub struct EntryMap {
    sel: Selection,
    alias: std::collections::HashMap<String, String>,
    open: HashSet<String>,
}

impl EntryMap {
    pub fn new(elements: &[RawElement], sel: &Selection) -> Self {
        let alias = variability::feature_id_to_qname(elements);
        let sel = variability::canon_selection(sel, &alias);
        let open = open_features_for(elements, &sel);
        EntryMap { sel, alias, open }
    }

    /// For every `features:` entry of `e` (as written) that the projection keeps, its index path in `e` and in the
    /// projected element, outermost first.
    pub fn retained_feature_paths(&self, e: &RawElement) -> Vec<(Vec<usize>, Vec<usize>)> {
        fn walk(m: &EntryMap, list: &[serde_yaml::Value], at: &[usize], pat: &[usize], out: &mut Vec<(Vec<usize>, Vec<usize>)>) {
            let mut kept = 0;
            for (i, x) in list.iter().enumerate() {
                if !entry_holds(x, &m.sel, &m.alias, &m.open) {
                    continue;
                }
                let (mut a, mut p) = (at.to_vec(), pat.to_vec());
                a.push(i);
                p.push(kept);
                kept += 1;
                out.push((a.clone(), p.clone()));
                if let Some(serde_yaml::Value::Sequence(sub)) = x.as_mapping().and_then(|mm| mm.get("features")) {
                    walk(m, sub, &a, &p, out);
                }
            }
        }
        let mut out = Vec::new();
        if let Some(l) = e.frontmatter.features.as_deref() {
            walk(self, l, &[], &[], &mut out);
        }
        out
    }
}

/// Remove from `e`'s inline `features:`, `connections:`, `flowConnections:`, `bindingConnections:` and
/// `successionConnections:` lists the mapping entries whose `appliesWhen:` is false under `sel`.
fn drop_inactive_entries(e: &mut RawElement, sel: &Selection, alias: &std::collections::HashMap<String, String>, open: &HashSet<String>) {
    let holds = |entry: &serde_yaml::Value| -> bool { entry_holds(entry, sel, alias, open) };
    let retain = |list: &mut Option<Vec<serde_yaml::Value>>| {
        if let Some(l) = list.as_mut() {
            l.retain(|x| holds(x));
        }
    };
    // A nested `features:` entry is gated by its own condition too, inside every entry that holds it (GH #601,
    // REQ-TRS-VARVAL-002 #semantics).
    fn nested(list: &mut [serde_yaml::Value], holds: &dyn Fn(&serde_yaml::Value) -> bool) {
        for x in list.iter_mut() {
            if let Some(serde_yaml::Value::Sequence(sub)) = x.as_mapping_mut().and_then(|m| m.get_mut("features")) {
                sub.retain(|y| holds(y));
                nested(sub, holds);
            }
        }
    }
    retain(&mut e.frontmatter.features);
    if let Some(l) = e.frontmatter.features.as_mut() {
        nested(l, &holds);
    }
    retain(&mut e.frontmatter.connections);
    retain(&mut e.frontmatter.flow_connections);
    retain(&mut e.frontmatter.binding_connections);
    retain(&mut e.frontmatter.succession_connections);
    // A sub-state or a transition of a state machine with its own condition (GH #649, ADR-SYS-SMVAR-001): a
    // sub-state that is left out takes its nested sub-states and transitions with it. A transition elsewhere that
    // names it stays, and is `W076` in this product: nothing leaves a product without a condition written on it.
    // An entry whose condition holds is a plain entry of this product, so the condition comes off it: the
    // completeness rules (`W072`, `W074`) then count it like any other. One that is still undecided at a staged
    // Configuration keeps it.
    fn machine(list: &mut Vec<serde_yaml::Value>, truth: &dyn Fn(&serde_yaml::Value) -> Option<bool>) {
        list.retain(|x| truth(x) != Some(false));
        for x in list.iter_mut() {
            let decided = truth(x) == Some(true);
            let Some(m) = x.as_mapping_mut() else { continue };
            if decided {
                m.remove("appliesWhen");
            }
            for key in ["transitions", "subStates"] {
                if let Some(serde_yaml::Value::Sequence(sub)) = m.get_mut(key) {
                    machine(sub, truth);
                }
            }
        }
    }
    let truth = |entry: &serde_yaml::Value| -> Option<bool> { entry_truth(entry, sel, alias, open) };
    if let Some(list) = e.frontmatter.sub_states.as_mut() {
        machine(list, &truth);
    }
    if let Some(list) = e.frontmatter.transitions.as_mut() {
        machine(list, &truth);
    }
}

/// Remove from `e.metadata` the map applications whose `appliesWhen:` is false under `sel`.
fn drop_inactive_applications(e: &mut RawElement, sel: &Selection, alias: &std::collections::HashMap<String, String>) {
    let Some(list) = e.frontmatter.metadata.as_mut() else { return };
    list.retain(|entry| {
        let Some(aw) = entry.get("appliesWhen") else { return true };
        match variability::applies_when_expr(aw) {
            Ok(Some(expr)) => {
                let expr = expr.canonicalize(&|q: &str| variability::canon_feature_ref(q, alias));
                expr.eval(&|q: &str| sel.get(q).copied().unwrap_or(false))
            }
            _ => true,
        }
    });
}

// ── reference taxonomy ──────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum RefKind {
    Structural,
    Traceability,
}

fn vstr(v: &serde_yaml::Value) -> Vec<String> {
    match v {
        serde_yaml::Value::String(s) => vec![s.clone()],
        serde_yaml::Value::Sequence(seq) => {
            seq.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()
        }
        _ => vec![],
    }
}

/// Outbound references that participate in escaping analysis, with their kind.
/// `appliesWhen` operands are intentionally excluded (they reference FeatureDefs).
pub fn outbound_refs(elem: &RawElement) -> Vec<(RefKind, String)> {
    let fm = &elem.frontmatter;
    let mut out: Vec<(RefKind, String)> = Vec::new();
    // structural / typing
    for v in [&fm.supertype, &fm.typed_by, &fm.redefines].into_iter().flatten() {
        for s in vstr(v) {
            out.push((RefKind::Structural, s));
        }
    }
    for xs in [&fm.subsets, &fm.references, &fm.crosses, &fm.allocated_from, &fm.allocated_to].into_iter().flatten() {
        for s in xs {
            out.push((RefKind::Structural, s.clone()));
        }
    }
    // An inline `features:` entry's `subsets:` (GH #600) is the owner's reference, like its own `subsets:`.
    for feat in fm.features.iter().flatten() {
        if let Some(v) = feat.as_mapping().and_then(|m| m.get("subsets")) {
            for s in vstr(v) {
                out.push((RefKind::Structural, s));
            }
        }
    }
    // traceability
    for xs in [&fm.verifies, &fm.satisfies, &fm.derived_from].into_iter().flatten() {
        for s in xs {
            out.push((RefKind::Traceability, s.clone()));
        }
    }
    // List-valued references of the analysis/process elements (GH #234): an inactive member
    // escapes as W019 rather than failing the element's own resolution check.
    for xs in [&fm.reviews, &fm.test_cases, &fm.demonstrates, &fm.confirms, &fm.supports, &fm.runs_on, &fm.analyses, &fm.covers, &fm.verifies_element].into_iter().flatten() {
        for s in xs {
            out.push((RefKind::Traceability, s.clone()));
        }
    }
    for entry in fm.evidence.iter().flatten() {
        // `Argument.evidence` entries are plain references; `PlanningItem.evidence` entries are
        // mappings whose `ref:` names an element (`path:` entries are files, not references).
        match entry {
            serde_yaml::Value::String(s) => out.push((RefKind::Traceability, s.clone())),
            serde_yaml::Value::Mapping(m) => {
                // A non-empty `rationale:` waives the entry (E716 treats it so): no escape either.
                let waived = m.get("rationale").and_then(|v| v.as_str()).is_some_and(|s| !s.trim().is_empty());
                if let Some(r) = m.get("ref").and_then(|v| v.as_str()).filter(|_| !waived) {
                    out.push((RefKind::Traceability, r.to_string()));
                }
            }
            _ => {}
        }
    }
    for s in [&fm.breakdown_adr, &fm.derived_from_safety_goal]
        .into_iter()
        .flatten()
        .chain(fm.derived_from_cybersecurity_goal.iter().flatten())
    {
        out.push((RefKind::Traceability, s.clone()));
    }
    // User-defined links (REQ-TRS-LINKTYPE-002): every well-formed `links:` target
    // is a traceability reference, exactly like `satisfies:` — an inactive target
    // escapes as W019 (and the lens suppresses its E632, below).
    if let crate::link_types::LinksField::Entries(entries) = crate::link_types::parse_links(fm) {
        for entry in entries.into_iter().filter(|e| e.key_ok) {
            for t in entry.targets.unwrap_or_default() {
                out.push((RefKind::Traceability, t));
            }
        }
    }
    out
}

/// Escaping references: an active element references one that resolves in the
/// full model but is inactive in the selection. Structural → E226 (error),
/// traceability → W019 (warning).
pub fn escaping_refs(full: &[RawElement], sel: &Selection) -> Vec<Finding> {
    escaping_refs_with(full, sel, &Resolver::new(full))
}

/// [`escaping_refs`] with the caller's resolver over `full`.
fn escaping_refs_with(full: &[RawElement], sel: &Selection, resolver: &Resolver) -> Vec<Finding> {
    let pkg = variability::package_conditions(full);
    let alias = variability::feature_id_to_qname(full);
    let sel = &variability::canon_selection(sel, &alias);
    let mut findings = Vec::new();
    let gate = |e: &RawElement| is_active_canon(e, sel, &pkg, &alias);
    for x in full {
        if !gate(x) || !plan_bound_here(x, full, resolver, &pkg, &alias, sel) || allocation_gated_off(x, full, resolver, &gate) {
            continue;
        }
        for (kind, target) in outbound_refs(x) {
            let Some(t) = resolver.resolve_ref(full, &target) else {
                continue; // truly dangling — a 150% concern (whole-model E102 etc.)
            };
            if is_active_canon(t, sel, &pkg, &alias) {
                continue;
            }
            // An element of the product that `satisfies:` a requirement the product does not have is vacuous, not a
            // dangling trace (GH #312); `verifies:`, `derivedFrom:` and the rest of the links still escape.
            if matches!(t.frontmatter.element_type, Some(ElementType::Requirement)) && x.frontmatter.satisfies.iter().flatten().any(|s| s == &target) {
                continue;
            }
            match kind {
                RefKind::Structural => findings.push(err(
                    "E226",
                    &x.file_path,
                    format!(
                        "structural reference to '{}' escapes the configuration — the target is inactive in this variant",
                        target
                    ),
                )),
                RefKind::Traceability => findings.push(warn(
                    "W019",
                    &x.file_path,
                    format!(
                        "traceability reference to '{}' escapes the configuration — the target is inactive in this variant",
                        target
                    ),
                )),
            }
        }
    }
    findings
}

/// Cross-reference-resolution codes suppressed in the lens: they are 150%-model
/// concerns (already covered by whole-model `validate`), and for targets that
/// exist-but-are-inactive the escaping-ref pass is authoritative. `E632` (an
/// unresolved `links:` target, REQ-TRS-LINKTYPE-002) is the user-defined-link
/// member of the same family, and `E110`–`E114` (unresolved supertype/typedBy/
/// subsets/redefines/satisfies, REQ-TRS-XREF-007) are the structural members:
/// a target pruned from the variant is E226/W019 here, never a dangling ref.
pub const LENS_SUPPRESS: &[&str] = &[
    "E102", "E103", "E104", "E105", "E106", "E110", "E111", "E112", "E113", "E114", "E320", "E632",
    // Per-kind resolution of list-valued references (GH #234): a member inactive in the variant is
    // a W019 escape; one that resolves nowhere is still reported by whole-model `validate`.
    "E601", "E603", "E704", "E716", "E851", "E855", "E891", "E894", "E897",
    // A `done` leaf PlanningItem whose only evidence is inactive here has no resolving evidence (E719):
    // the same cascade, reported as the W019 escape instead.
    "E719",
    // Likewise a `done` PlanningItem whose criterion is met only by evidence inactive here (E737, GH #624).
    "E737",
    // The lens keeps only the stored Configuration being validated (GH #245), so the base it inherits
    // from (`derivedFrom:`) is not in the projected set: a dangling base is reported by whole-model
    // `validate`, not here.
    "E234",
    // Generator drift (REQ-TRS-PLUGIN-003) is read against the element set a manifest recorded, which
    // is the whole model or the manifest's own config: reported by whole-model `validate` only.
    "W554",
];

/// An `Allocation` is gated by the AND of its endpoints' gates (GH #234): inactive when any
/// endpoint that exists in the full model is inactive. `active` answers for a full-model element.
fn allocation_gated_off(x: &RawElement, full: &[RawElement], resolver: &Resolver, active: &dyn Fn(&RawElement) -> bool) -> bool {
    if x.frontmatter.element_type.as_ref() != Some(&ElementType::Allocation) {
        return false;
    }
    let fm = &x.frontmatter;
    let mut endpoints: Vec<String> = fm.allocated_from.iter().flatten().chain(fm.allocated_to.iter().flatten()).cloned().collect();
    // The `features: [{allocatedFrom, allocatedTo}]` form names endpoints too.
    for f in fm.features.iter().flatten() {
        if let Some(m) = f.as_mapping() {
            for key in ["allocatedFrom", "allocatedTo"] {
                if let Some(v) = m.get(key) {
                    endpoints.extend(vstr(v));
                }
            }
        }
    }
    endpoints.iter().filter_map(|r| resolver.resolve_ref(full, r)).any(|t| !active(t))
}

/// `I750` for each element a staged projection retains and `W752` for each that relies on the
/// absence of a retained one — the same report `residual` shows (`REQ-TRS-BT-033`).
pub fn retention_findings(full: &[RawElement], cfg_idx: usize) -> Vec<Finding> {
    let rep = crate::retention::report(full, cfg_idx);
    let file_of = |q: &str| full.iter().find(|e| e.qualified_name == q).map(|e| e.file_path.clone()).unwrap_or_default();
    let mut out = Vec::new();
    for r in &rep.retained {
        out.push(Finding {
            code: "I750",
            file: file_of(&r.qname),
            message: format!(
                "{} '{}' is variant-retained: its appliesWhen depends on {}, still open at this Configuration's stage",
                r.kind, r.id.as_deref().unwrap_or(&r.qname), r.because.join(", ")
            ),
            severity: Severity::Info,
        });
    }
    for r in &rep.reliances {
        out.push(warn(
            "W752",
            &file_of(&r.dependent),
            format!("'{}' relies on the absence of '{}', which is variant-retained (its condition is still open)", r.dependent, r.retained),
        ));
    }
    out
}

/// Full re-validation in the lens (REQ-TRS-PROJ-002): escaping refs plus the
/// standard validator over the projected subset (minus the suppressed
/// resolution codes).
pub fn validate_projected(
    full: &[RawElement],
    config: &ValidateConfig,
    sel: &Selection,
) -> Vec<Finding> {
    // One resolver over the full model for the escaping references and the projection (GH #429).
    let resolver = Resolver::new(full);
    let mut findings = escaping_refs_with(full, sel, &resolver);
    crate::stage_timer::mark("escaping references");
    // What the stage leaves undecided, and what relies on its absence (REQ-TRS-BT-032/033).
    {
        let canon = variability::canon_selection(sel, &variability::feature_id_to_qname(full));
        if let Some(i) = crate::placeholders::matching_config(full, &canon).and_then(|c| full.iter().position(|e| std::ptr::eq(e, c))) {
            findings.extend(retention_findings(full, i));
        }
    }
    crate::stage_timer::mark("retention");
    let mut active = project_raw_with(full, sel, &resolver);
    // Per-configuration findings (W015) are about the selected variant only: keep the
    // stored Configuration(s) whose selection is this one, drop the others so a
    // requirement is not reported against configurations outside the lens (GH #245).
    // When the lens is a stored Configuration (`current_config`, set by `resolve_selection` and
    // `validate --all-configs`), keep that one only: another Configuration with the same selection
    // is another product, and its findings are not this one's (GH #630, REQ-TRS-CFGVAL-012). An
    // ad-hoc feature set names no Configuration and keeps every one with its selection.
    let wanted = variability::canon_selection(sel, &variability::feature_id_to_qname(full));
    let own = current_config().filter(|q| {
        full.iter().any(|e| {
            e.frontmatter.element_type.as_ref() == Some(&ElementType::Configuration)
                && &e.qualified_name == q
                && canonical_selection(full, e) == wanted
        })
    });
    active.retain(|e| {
        e.frontmatter.element_type.as_ref() != Some(&ElementType::Configuration)
            || match &own {
                Some(q) => &e.qualified_name == q,
                None => canonical_selection(full, e) == wanted,
            }
    });
    // What the stored Configuration consolidates is judged over the whole model (GH #633).
    let consolidation = own.as_deref().and_then(|q| consolidation_findings(full, config, &resolver, q));
    // Machines are checked at this variant's parameter values (GH #328). Only the machine-check view substitutes
    // them: the elements themselves keep their symbolic text, which suspect links and baselines hash.
    let mut config = config.clone();
    config.machine_config = crate::placeholders::matching_config(full, &wanted).map(|c| c.qualified_name.clone());
    config.projected = true;
    crate::stage_timer::mark("projection");
    let res = validator::validate_with_config(&active, &config);
    // Tagged values that hold a feature-parameter placeholder are checked at this variant's value
    // (REQ-TRS-META-015). Only a substituted copy is checked, and only for the typed-value codes.
    // A value bound to a feature parameter (GH #601) is checked against its data type (E681/E682) the same way.
    let bound = crate::placeholders::values_any(&active);
    if crate::placeholders::metadata_any(&active) || bound {
        let mut view = active.clone();
        crate::placeholders::substitute(&mut view, full, &wanted);
        let typed = validator::validate_with_config(&view, &config);
        // The value codes (E681/E682, and GH #599's E684–E686/W684) found only once the bound values are substituted.
        let value_code = |c: &str| matches!(c, "E681" | "E682" | "E684" | "E685" | "E686" | "W684");
        let raw: HashSet<(String, String)> = res.findings.iter().filter(|f| value_code(f.code)).map(|f| (f.file.clone(), f.message.clone())).collect();
        // GH #625: with a stored Configuration the validator has checked the data types of its bound values already
        // (`placeholders::bound_value_findings`, naming it), so they are not reported a second time from here.
        let named = config.machine_config.is_some();
        findings.extend(typed.findings.into_iter().filter(|f| {
            matches!(f.code, "E322" | "E323" | "E324" | "E325" | "E326" | "E327")
                || (bound
                    && value_code(f.code)
                    && !(named && matches!(f.code, "E681" | "E682" | "E684"))
                    && !raw.contains(&(f.file.clone(), f.message.clone())))
        }));
    }
    findings.extend(
        res.findings
            .into_iter()
            // The `[coverage]` table's own findings are about the file, not the variant: reported once by
            // plain `validate`, not once per projected configuration.
            .filter(|f| !LENS_SUPPRESS.contains(&f.code) && !(f.code == "E898" && f.file.ends_with(".syscribe.toml")))
            // The lens's own consolidation codes of the Configuration are replaced by the whole-model ones.
            .filter(|f| !consolidation.as_ref().is_some_and(|(file, _)| f.file == *file && CONSOLIDATION_CODES.contains(&f.code))),
    );
    if let Some((_, own_codes)) = consolidation {
        findings.extend(own_codes);
    }
    findings
}

/// The codes about what a Configuration consolidates through `subConfigurations:` (REQ-TRS-HPLE-001..004).
pub const CONSOLIDATION_CODES: &[&str] = &["E516", "E517", "E518", "E519", "E523", "W513"];

/// The consolidation codes of the stored Configuration `qname`, judged over the whole model `full`, with its file
/// (GH #633, REQ-TRS-CFGVAL-012). The lens keeps that Configuration only, so a local Configuration it consolidates
/// is not in the projected set: there it would not resolve (a false `E516`) and its own errors could not make this
/// one's `E518`. `None` when no `subConfigurations:` entry resolves in the model itself: a peer entry is judged
/// the same in the lens, and the whole-model run is not needed.
fn consolidation_findings(full: &[RawElement], config: &ValidateConfig, resolver: &Resolver, qname: &str) -> Option<(String, Vec<Finding>)> {
    let cfg = full
        .iter()
        .find(|e| e.frontmatter.element_type.as_ref() == Some(&ElementType::Configuration) && e.qualified_name == qname)?;
    let entries = cfg.frontmatter.sub_configurations.as_ref()?;
    if !entries.iter().any(|sc| !sc.trim().is_empty() && resolver.resolve_ref(full, sc.trim()).is_some()) {
        return None;
    }
    // A local target's validity is read off the errors plain `validate` raises on its file, so the whole model is
    // validated, as plain `validate` does; only this Configuration's consolidation codes are taken from it.
    let whole = validator::validate_with_config(full, config);
    crate::stage_timer::mark("consolidation");
    let own = whole.findings.into_iter().filter(|f| f.file == cfg.file_path && CONSOLIDATION_CODES.contains(&f.code)).collect();
    Some((cfg.file_path.clone(), own))
}

#[cfg(test)]
mod config_flag_tests {
    use super::*;

    fn elem(qname: &str, yaml: &str) -> RawElement {
        RawElement {
            qualified_name: qname.to_string(),
            file_path: format!("{qname}.md"),
            frontmatter: serde_yaml::from_str(yaml).unwrap(),
            doc: String::new(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: vec![],
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        }
    }

    /// REQ-TRS-PROJ-001 — with no feature model, the library resolver stays
    /// dormant but a `--config` flag naming no stored Configuration is a usage
    /// error naming the cause; one naming a stored Configuration (a MagicGrid
    /// parametric variant) stays dormant, by id or qname.
    #[test]
    fn config_flag_on_a_model_without_a_feature_model() {
        let m = vec![
            elem("REQ-A", "type: Requirement\nid: REQ-PJ-001\n"),
            elem("Variants::CONF-PJ-VAR-001", "type: Configuration\nid: CONF-PJ-VAR-001\nname: v\n"),
        ];
        assert!(matches!(resolve_selection(&m, "CONF-X"), SelectionOutcome::Dormant));
        match resolve_config_flag(&m, "CONF-X") {
            SelectionOutcome::Error(msg) => {
                assert!(msg.contains("CONF-X") && msg.contains("declares no feature model"), "{msg}")
            }
            _ => panic!("expected a usage error"),
        }
        assert!(matches!(resolve_config_flag(&m, "CONF-PJ-VAR-001"), SelectionOutcome::Dormant));
        assert!(matches!(resolve_config_flag(&m, "Variants::CONF-PJ-VAR-001"), SelectionOutcome::Dormant));
    }

    /// With a feature model present, the flag resolver behaves exactly like
    /// `resolve_selection` (resolved or the usual unresolvable error).
    #[test]
    fn config_flag_with_a_feature_model_matches_resolve_selection() {
        let m = vec![
            elem("Features::A", "type: FeatureDef\nid: FEAT-PJ-A\nname: A\n"),
            elem("CONF-PJ-001", "type: Configuration\nid: CONF-PJ-001\nname: c\nfeatures:\n  Features::A: true\n"),
        ];
        assert!(matches!(resolve_config_flag(&m, "CONF-PJ-001"), SelectionOutcome::Resolved(_)));
        assert!(matches!(resolve_config_flag(&m, "Features::A"), SelectionOutcome::Resolved(_)));
        match resolve_config_flag(&m, "CONF-NOPE") {
            SelectionOutcome::Error(msg) => assert!(!msg.contains("declares no feature model"), "{msg}"),
            _ => panic!("expected the ordinary unresolvable error"),
        }
    }
}
