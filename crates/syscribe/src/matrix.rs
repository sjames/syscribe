//! `syscribe matrix` — feature-model-driven Requirement × Configuration coverage
//! grid (REQ-TRS-VAR-004).
//!
//! Rows are requirements; columns are the model's `Configuration` elements. Each
//! cell classifies the (requirement, configuration) pair as:
//!
//! * `na` — the requirement's `appliesWhen:` is not satisfied by the configuration's
//!   selections (it does not exist in this variant);
//! * `covered` — the requirement is active and a non-draft TestCase that runs in this
//!   configuration verifies it;
//! * `budget` — the requirement is active, no non-draft TestCase covers it, and the budget roll-up of this
//!   configuration's projected model verifies it (`verificationMethod: analysis`, every `budgetChecks:` entry
//!   passes; REQ-TRS-BUD-007, GH #570) — budget analysis, not a TestCase; counted as covered;
//! * `gap` — the requirement is active but no such TestCase exists.
//!
//! When the variability dimension is dormant (REQ-TRS-VAR-001) the command
//! prints a notice and falls back to a flat requirement/testcase view.

use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use syscribe_model::{
    element::{ElementType, RawElement},
    results::ResultsData,
    variability::{self, FeatureExpr},
};

use crate::export::SCHEMA_VERSION;
use crate::query::{tc_verdict, TcVerdict};

fn is_type(e: &RawElement, t: ElementType) -> bool {
    e.frontmatter.element_type.as_ref() == Some(&t)
}

/// Display id: stable `id:` when present, else qualified name.
fn disp_id(e: &RawElement) -> String {
    e.frontmatter
        .id
        .clone()
        .unwrap_or_else(|| e.qualified_name.clone())
}

/// REQ-TRS-ORDER-001 — order requirement rows by `displayOrder` (ascending, unset
/// sinking last), tie-broken by display id, so the matrix follows the authored
/// reading order rather than pure identifier order.
fn sort_reqs_by_display_order(reqs: &mut [&RawElement]) {
    reqs.sort_by(|a, b| {
        a.frontmatter
            .display_order_key()
            .total_cmp(&b.frontmatter.display_order_key())
            .then_with(|| disp_id(a).cmp(&disp_id(b)))
    });
}

/// Cross-reference identity keys an inbound `verifies:` entry may use.
fn keys(e: &RawElement) -> Vec<String> {
    let mut k = vec![e.qualified_name.clone()];
    if let Some(id) = &e.frontmatter.id {
        k.push(id.clone());
    }
    k
}

thread_local! {
    /// The `--stage` of this `matrix` run (REQ-TRS-BT-035): the grid is shown as it can be
    /// known at that binding stage. Set once here for the same reason as `SELECT`.
    static STAGE: std::cell::RefCell<Option<syscribe_model::binding_time::BindingTime>> = const { std::cell::RefCell::new(None) };
    /// The `--select` stereotype selectors of this `matrix` run (REQ-TRS-META-024). A run is one process,
    /// and the row filter sits several calls below the command, so the selectors are set once here.
    static SELECT: std::cell::RefCell<Vec<syscribe_model::tagged_values::Selector>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The cells of the last grid whose verdict rests on transferred evidence (ADR-SYS-EVXFER-001):
    /// (requirement, configuration) → source Configurations. Empty with transfer off.
    static TRANSFERRED: std::cell::RefCell<BTreeMap<(String, String), BTreeSet<String>>> = const { std::cell::RefCell::new(BTreeMap::new()) };
    /// The cells of the last grid with a covering TestCase whose global pass is withheld from that Configuration
    /// (ADR-SYS-EVXFER-002): (requirement, configuration). Empty with transfer off.
    static WITHHELD: std::cell::RefCell<BTreeSet<(String, String)>> = const { std::cell::RefCell::new(BTreeSet::new()) };
    /// `matrix --repos` (GH #543): the rows that are peer requirements, display id → repo alias. Empty without it.
    static PEERS: std::cell::RefCell<std::collections::HashMap<String, String>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Tag these rows (display id → `[repos]` alias) as peer requirements (`matrix --repos`).
pub fn set_peer_rows(rows: std::collections::HashMap<String, String>) {
    PEERS.with(|p| *p.borrow_mut() = rows);
}

/// The repo alias of a peer requirement row.
fn peer_repo(id: &str) -> Option<String> {
    PEERS.with(|p| p.borrow().get(id).cloned())
}

/// A row label: the display id, tagged `[repo <alias>]` for a peer requirement.
fn row_label(id: &str) -> String {
    match peer_repo(id) {
        Some(a) => format!("{id} {}", crate::peercov::tag(&a)),
        None => id.to_string(),
    }
}

/// Add `"repo"` to a row or gap object of a peer requirement.
fn with_repo(mut v: serde_json::Value, id: &str) -> serde_json::Value {
    if let Some(a) = peer_repo(id) {
        v["repo"] = json!(a);
    }
    v
}

/// Show the grid as known at binding stage `stage` (`None`: as authored, the default).
pub fn set_stage(stage: Option<syscribe_model::binding_time::BindingTime>) {
    STAGE.with(|s| *s.borrow_mut() = stage);
}

/// Keep only the requirement rows that satisfy every selector.
pub fn set_select(sels: Vec<syscribe_model::tagged_values::Selector>) {
    SELECT.with(|s| *s.borrow_mut() = sels);
}

fn has_tag(e: &RawElement, tag: &str) -> bool {
    e.frontmatter
        .tags
        .as_ref()
        .is_some_and(|ts| ts.iter().any(|t| t == tag))
}

pub fn cmd_matrix(
    elements: &[RawElement],
    json: bool,
    tag: Option<&str>,
    status: Option<&str>,
    gaps_only: bool,
    results: Option<&ResultsData>,
    linked_only: bool,
) {
    cmd_matrix_inner(elements, json, tag, status, gaps_only, false, results, linked_only)
}

/// `matrix --features`: Feature × Configuration selection grid. Rows are
/// `FeatureDef`s, columns are `Configuration`s; a cell is `✓` where the feature
/// is selected `true` in that configuration.
pub fn cmd_matrix_features(elements: &[RawElement], json: bool) {
    if !variability::is_active(elements) {
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "schemaVersion": SCHEMA_VERSION,
                    "note": "no feature model present",
                    "columns": Vec::<String>::new(),
                    "rows": Vec::<serde_json::Value>::new(),
                }))
                .unwrap()
            );
        } else {
            println!("No feature model present — no feature × configuration matrix.");
        }
        return;
    }

    let mut configs: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::Configuration))
        .collect();
    configs.sort_by_key(|e| disp_id(e));
    // Selections keyed by a FeatureDef's FEAT-* id are normalized to the qname so
    // an id-keyed config selects the same feature as a qname-keyed one (REQ-TRS-ID-006).
    let feat_alias = variability::feature_id_to_qname(elements);
    let cfg_sel: Vec<(String, BTreeMap<String, bool>)> = configs
        .iter()
        .map(|c| (disp_id(c), variability::canon_selection(&c.frontmatter.feature_selections(), &feat_alias)))
        .collect();

    let mut feats: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::FeatureDef))
        .collect();
    feats.sort_by_key(|e| e.qualified_name.clone());

    let selected = |sel: &BTreeMap<String, bool>, q: &str| sel.get(q).copied().unwrap_or(false);
    // The selections the feature tree implies rather than the Configuration names
    // (ADR-SYS-CFGVAL-002): `(✓)` in the text grid, `implied` in JSON.
    let implied: Vec<BTreeMap<String, Option<String>>> = configs.iter().map(|c| c.frontmatter.implied_feature_selections()).collect();

    if json {
        let columns: Vec<String> = cfg_sel.iter().map(|(c, _)| c.clone()).collect();
        let rows: Vec<_> = feats
            .iter()
            .map(|fd| {
                let mut cells = serde_json::Map::new();
                let mut why = serde_json::Map::new();
                for ((cid, sel), imp) in cfg_sel.iter().zip(&implied) {
                    cells.insert(cid.clone(), json!(selected(sel, &fd.qualified_name)));
                    if let Some(by) = imp.get(&fd.qualified_name) {
                        why.insert(cid.clone(), json!(if by.is_some() { "implied" } else { "mandatory" }));
                    }
                }
                let mut row = json!({ "feature": fd.qualified_name, "cells": cells });
                if !why.is_empty() {
                    row["implied"] = serde_json::Value::Object(why);
                }
                row
            })
            .collect();
        let doc = json!({
            "schemaVersion": SCHEMA_VERSION,
            "columns": columns,
            "rows": rows,
        });
        println!("{}", serde_json::to_string_pretty(&doc).unwrap());
        return;
    }

    println!(
        "# Feature Matrix ({} features × {} configurations)",
        feats.len(),
        cfg_sel.len()
    );
    println!();
    print!("| Feature |");
    for (cid, _) in &cfg_sel {
        print!(" {} |", cid);
    }
    println!();
    print!("|---|");
    for _ in &cfg_sel {
        print!("---|");
    }
    println!();
    for fd in &feats {
        print!("| {} |", fd.qualified_name);
        for ((_, sel), imp) in cfg_sel.iter().zip(&implied) {
            let cell = match (selected(sel, &fd.qualified_name), imp.contains_key(&fd.qualified_name)) {
                (true, true) => "(✓)",
                (true, false) => "✓",
                _ => "",
            };
            print!(" {} |", cell);
        }
        println!();
    }
    println!();
    if implied.iter().any(|m| !m.is_empty()) {
        println!("Legend: ✓ selected · (✓) implied by the feature tree (an ancestor of a selected feature, or a mandatory feature), not named by the Configuration");
    } else {
        println!("Legend: ✓ selected");
    }
}

/// One participating TestCase of a column: `(effective appliesWhen, verifies, verdict, is_draft, transferred from,
/// global pass withheld)`. `transferred from` names the Configurations whose evidence the verdict rests on
/// (ADR-SYS-EVXFER-001), empty for direct evidence; the last is true when the column withholds the TestCase's global
/// pass (ADR-SYS-EVXFER-002).
type ColTc = (Option<FeatureExpr>, Vec<String>, TcVerdict, bool, Vec<String>, bool);

/// Classify one (requirement, configuration-selection) cell as
/// `"na" | "covered" | "passing" | "gap"`. Single definition shared by the
/// `matrix` grid and the `audit` coverage rollup (REQ-TRS-OUT-013).
///
/// `pkg` is the transitive package appliesWhen map; `tcs` are the non-draft
/// TestCases as `(effective appliesWhen, verifies, verdict)`; `evidence` is the
/// executed-results sidecar (None ⇒ no `"passing"` upgrade).
fn cell_state(
    r: &RawElement,
    sel: &BTreeMap<String, bool>,
    pkg: &std::collections::HashMap<String, serde_yaml::Value>,
    alias: &std::collections::HashMap<String, String>,
    tcs: &[ColTc],
    evidence: Option<&ResultsData>,
    open: &std::collections::HashSet<String>,
    budget: &BTreeSet<String>,
) -> &'static str {
    // A feature still open at the viewed stage is unknown, not false (REQ-TRS-BT-035). With
    // nothing open this is the plain two-valued grid.
    let known = |q: &str| if open.contains(q) { None } else { Some(sel.get(q).copied().unwrap_or(false)) };
    let rexpr = variability::effective_expr_canon(r, pkg, alias);
    match rexpr.as_ref().map_or(Some(true), |e| e.eval_tri(&known)) {
        Some(false) => return "na",
        // Whether the requirement exists in this variant is not decided at this stage.
        None => return "open",
        Some(true) => {}
    }
    let rkeys = keys(r);
    let mut nondraft_covered = false;
    let mut draft_covered = false;
    let mut maybe_covered = false;
    let mut any_pass = false;
    let mut any_direct_pass = false;
    let mut any_fail = false;
    for (texpr, ver, verdict, is_draft, from, _) in tcs {
        if !ver.iter().any(|v| rkeys.iter().any(|k| k == v)) {
            continue;
        }
        match texpr.as_ref().map_or(Some(true), |e| e.eval_tri(&known)) {
            Some(false) => continue,
            None => {
                maybe_covered = true;
                continue;
            }
            Some(true) => {}
        }
        if *is_draft {
            draft_covered = true;
        } else {
            nondraft_covered = true;
            match verdict {
                TcVerdict::Pass => {
                    any_pass = true;
                    any_direct_pass |= from.is_empty();
                }
                TcVerdict::Fail => any_fail = true,
                _ => {}
            }
        }
    }
    // A non-draft TestCase is real coverage; a draft-only link is `planned` intent.
    if !nondraft_covered && budget.contains(&disp_id(r)) {
        // Verified by budget analysis in this configuration, not by a TestCase (GH #570).
        "budget"
    } else if nondraft_covered {
        if evidence.is_some() && any_pass {
            // Passing only on evidence another Configuration transferred (ADR-SYS-EVXFER-001): a distinct state.
            if any_direct_pass {
                "passing"
            } else {
                "passing*"
            }
        } else if evidence.is_some() && any_fail {
            "failing"
        } else {
            "covered"
        }
    } else if draft_covered {
        "planned"
    } else if maybe_covered {
        // Only a TestCase whose own condition is still open could cover it.
        "open"
    } else {
        "gap"
    }
}

/// TestCases that participate in coverage, as `(effective appliesWhen, verifies,
/// verdict)`. Non-draft TestCases always participate; a *draft* TestCase joins
/// only once executed evidence shows it passing (issue #21) — without a results
/// sidecar a draft TestCase is excluded, matching the linked-coverage view.
/// Every TestCase as `(effective appliesWhen, verifies, verdict, is_draft)`. Unlike
/// before, draft TestCases are retained (flagged) so the classifier can report a
/// draft-only-linked requirement as `planned` rather than dropping the link.
fn participating_tcs(
    elements: &[RawElement],
    pkg: &std::collections::HashMap<String, serde_yaml::Value>,
    feat_alias: &std::collections::HashMap<String, String>,
    evidence: Option<&ResultsData>,
) -> Vec<ColTc> {
    elements
        .iter()
        .filter(|e| is_type(e, ElementType::TestCase))
        .map(|e| {
            let from = evidence
                .and_then(|ev| ev.transfers.get(&syscribe_model::result_join::canonical(e)))
                .filter(|n| n.rests_on_transfer())
                .map(|n| n.counted.iter().cloned().collect())
                .unwrap_or_default();
            let withheld = evidence.is_some_and(|ev| ev.withheld.contains_key(&syscribe_model::result_join::canonical(e)));
            (
                variability::effective_expr_canon(e, pkg, feat_alias),
                e.frontmatter.verifies.clone().unwrap_or_default(),
                tc_verdict(e, evidence),
                e.frontmatter.status.as_deref() == Some("draft"),
                from,
                withheld,
            )
        })
        .collect()
}

/// The participating TestCases of each configuration column, judged on that configuration's own
/// evidence (GH #258, REQ-TRS-CFGRES-001). Without per-configuration evidence every column shares
/// the global verdicts, as before.
fn column_tcs(
    elements: &[RawElement],
    pkg: &std::collections::HashMap<String, serde_yaml::Value>,
    alias: &std::collections::HashMap<String, String>,
    evidence: Option<&ResultsData>,
    ids: &[String],
) -> Vec<Vec<ColTc>> {
    // ADR-SYS-EVXFER-001: with `[results] transfer` on, a column also reads the evidence other Configurations transfer,
    // and global evidence counts for it only on an invariant slice (ADR-SYS-EVXFER-002).
    let settings = syscribe_model::evidence_transfer::active();
    let per_config = evidence.is_some_and(|e| syscribe_model::evidence_transfer::needs_config_views(e, &settings));
    let xfer = syscribe_model::evidence_transfer::Transfer::new(elements, &settings);
    ids.iter()
        .map(|id| {
            if per_config {
                let own = evidence.map(|e| xfer.effective_for_config(e, id));
                participating_tcs(elements, pkg, alias, own.as_ref())
            } else {
                participating_tcs(elements, pkg, alias, evidence)
            }
        })
        .collect()
}

/// Per configuration column, the requirements the budget roll-up of that configuration's projected model verifies
/// (`budgets::verified_by_budget`, the rule `validate` and `requirement-coverage` apply; GH #570). A flat model is
/// one column over the whole model. Nothing is projected when no requirement declares `budgetChecks:`.
fn column_budgets(elements: &[RawElement], cfg_sel: &[(String, BTreeMap<String, bool>)]) -> Vec<BTreeSet<String>> {
    if !elements.iter().any(|e| e.frontmatter.budget_checks.is_some()) {
        return vec![BTreeSet::new(); cfg_sel.len()];
    }
    let root = syscribe_model::vis::derive::context::model_root();
    let verified = |els: &[RawElement]| syscribe_model::budgets::verified_by_budget(els, &syscribe_model::resolver::Resolver::new(els), root.as_deref());
    if !variability::is_active(elements) {
        return vec![verified(elements); cfg_sel.len()];
    }
    cfg_sel.iter().map(|(_, sel)| verified(&syscribe_model::projection::project(elements, sel))).collect()
}

/// The requirements the budget roll-up verifies in the flat (no-feature-model) view.
fn flat_budget(elements: &[RawElement]) -> BTreeSet<String> {
    column_budgets(elements, &[(String::new(), BTreeMap::new())]).pop().unwrap_or_default()
}

/// Compute the active (feature-model) coverage grid: the configuration columns,
/// the per-requirement cell states (honouring tag/status/`--gaps-only` filters),
/// and the coverage rollup. Shared by the text and JSON renderers.
#[allow(clippy::type_complexity)]
fn active_grid(
    elements: &[RawElement],
    tag: Option<&str>,
    status: Option<&str>,
    gaps_only: bool,
    evidence: Option<&ResultsData>,
) -> (
    Vec<(String, BTreeMap<String, bool>)>,
    Vec<(String, Vec<&'static str>)>,
    Coverage,
) {
    // Columns: the model's Configuration elements, sorted by id.
    let mut configs: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::Configuration))
        .collect();
    configs.sort_by_key(|e| disp_id(e));
    let feat_alias = variability::feature_id_to_qname(elements);
    let cfg_sel: Vec<(String, BTreeMap<String, bool>)> = configs
        .iter()
        .map(|c| (disp_id(c), variability::canon_selection(&c.frontmatter.feature_selections(), &feat_alias)))
        .collect();
    // What each column cannot yet know at the viewed stage (`--stage`); empty by default.
    let view_stage = STAGE.with(|s| *s.borrow());
    let open_sets: Vec<std::collections::HashSet<String>> = configs
        .iter()
        .map(|c| match (view_stage, elements.iter().position(|e| std::ptr::eq(e, *c))) {
            (Some(st), Some(i)) => syscribe_model::staging::open_features_at(elements, i, st),
            _ => std::collections::HashSet::new(),
        })
        .collect();

    // Rows: requirements (optionally tag- and status-filtered), sorted by id.
    let mut reqs: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::Requirement))
        .filter(|e| tag.is_none_or(|t| has_tag(e, t)))
        .filter(|e| status.is_none_or(|s| e.frontmatter.status.as_deref() == Some(s)))
        .collect();
    let selectors = SELECT.with(|s| s.borrow().clone());
    if !selectors.is_empty() {
        let resolver = syscribe_model::resolver::Resolver::new(elements);
        reqs.retain(|e| selectors.iter().all(|sel| syscribe_model::tagged_values::selector_matches(elements, &resolver, e, sel)));
    }
    sort_reqs_by_display_order(&mut reqs);

    // Effective conditions honour transitive package appliesWhen (REQ-TRS-VAR-006).
    let pkg = variability::package_conditions(elements);
    let ids: Vec<String> = cfg_sel.iter().map(|(id, _)| id.clone()).collect();
    let col_tcs = column_tcs(elements, &pkg, &feat_alias, evidence, &ids);
    let col_budget = column_budgets(elements, &cfg_sel);

    // Materialise each retained row's cell states once: (id, [state per column]).
    // `--gaps-only` keeps only rows that have at least one `gap` cell (dropping
    // fully-covered and all-N/A rows).
    let grid: Vec<(String, Vec<&'static str>)> = reqs
        .iter()
        .map(|r| {
            let cells: Vec<&'static str> = cfg_sel
                .iter()
                .zip(col_tcs.iter())
                .zip(open_sets.iter())
                .zip(col_budget.iter())
                .map(|((((_, sel), tcs), open), budget)| cell_state(r, sel, &pkg, &feat_alias, tcs, evidence, open, budget))
                .collect();
            (disp_id(r), cells)
        })
        .filter(|(_, cells)| !gaps_only || cells.contains(&"gap"))
        .collect();

    // The sources of every evidenced cell that rests on transfer, for the footnote and `--json`.
    let mut transferred: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut withheld: BTreeSet<(String, String)> = BTreeSet::new();
    for r in &reqs {
        let rkeys = keys(r);
        for ((cid, sel), tcs) in cfg_sel.iter().zip(col_tcs.iter()) {
            for (texpr, ver, _, is_draft, from, held) in tcs {
                if *is_draft || !ver.iter().any(|v| rkeys.iter().any(|k| k == v)) {
                    continue;
                }
                if !from.is_empty() {
                    transferred.entry((disp_id(r), cid.clone())).or_default().extend(from.iter().cloned());
                }
                if *held && texpr.as_ref().is_none_or(|e| e.eval(&|q: &str| sel.get(q).copied().unwrap_or(false))) {
                    withheld.insert((disp_id(r), cid.clone()));
                }
            }
        }
    }
    TRANSFERRED.with(|t| *t.borrow_mut() = transferred);
    WITHHELD.with(|t| *t.borrow_mut() = withheld);

    let coverage = Coverage::compute(&cfg_sel, &grid);
    (cfg_sel, grid, coverage)
}

/// A covering TestCase of the cell has its global pass withheld from the Configuration (ADR-SYS-EVXFER-002).
fn cell_withheld(req: &str, config: &str) -> bool {
    WITHHELD.with(|t| t.borrow().contains(&(req.to_string(), config.to_string())))
}

/// The source Configurations of a cell whose verdict rests on transferred evidence, from the last grid.
fn cell_transfers(req: &str, config: &str) -> Option<BTreeSet<String>> {
    TRANSFERRED.with(|t| t.borrow().get(&(req.to_string(), config.to_string())).cloned())
}

/// The flat (no-feature-model) `matrix --json` document. Shared by the CLI
/// dormant path and `matrix_json`, so the JSON is identical either way.
fn dormant_json(elements: &[RawElement], status: Option<&str>, gaps_only: bool) -> serde_json::Value {
    let mut reqs: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::Requirement))
        .filter(|e| status.is_none_or(|s| e.frontmatter.status.as_deref() == Some(s)))
        .collect();
    sort_reqs_by_display_order(&mut reqs);

    let tcs: Vec<Vec<String>> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::TestCase))
        .filter(|e| e.frontmatter.status.as_deref() != Some("draft"))
        .map(|e| e.frontmatter.verifies.clone().unwrap_or_default())
        .collect();
    let verified_by = |r: &RawElement| -> bool {
        let rkeys = keys(r);
        tcs.iter().any(|ver| ver.iter().any(|v| rkeys.iter().any(|k| k == v)))
    };
    // Verified by budget analysis, not a TestCase (GH #570).
    let budget = flat_budget(elements);
    let by_budget = |id: &str, cov: bool| !cov && budget.contains(id);
    let grid: Vec<(String, bool)> = reqs
        .iter()
        .map(|r| (disp_id(r), verified_by(r)))
        .filter(|(id, cov)| !gaps_only || !(*cov || by_budget(id, *cov)))
        .collect();
    let covered = grid.iter().filter(|(id, c)| *c || by_budget(id, *c)).count() as u32;
    let applicable = grid.len() as u32;
    let pct = Coverage::pct(covered, applicable);
    let rows: Vec<_> = grid
        .iter()
        .map(|(id, cov)| {
            let mut row = json!({ "id": id, "verified": *cov || by_budget(id, *cov) });
            if by_budget(id, *cov) {
                row["verifiedBy"] = json!("budget");
            }
            with_repo(row, id)
        })
        .collect();
    let gaps: Vec<_> = grid
        .iter()
        .filter(|(id, cov)| !*cov && !by_budget(id, *cov))
        .filter_map(|(id, _)| reqs.iter().find(|r| &disp_id(r) == id).map(|r| gap_entry(elements, r, "gap", None)))
        .collect();
    json!({
        "schemaVersion": SCHEMA_VERSION,
        "note": "no feature model present — flat coverage view",
        "columns": Vec::<String>::new(),
        "rows": rows,
        "gaps": gaps,
        "coverage": json!({
            "perConfig": serde_json::Map::new(),
            "overall": { "covered": covered, "applicable": applicable, "pct": pct },
        }),
    })
}

/// The actionable detail of one gap cell (GH #424): the requirement and its file, the configuration, what to do and the
/// ids needed to do it — the tests already linked (id, status, file) and, when none is, the next free test id.
fn gap_entry(elements: &[RawElement], req: &RawElement, state: &str, config: Option<&str>) -> serde_json::Value {
    let rkeys = keys(req);
    let tests: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::TestCase))
        .filter(|e| e.frontmatter.verifies.iter().flatten().any(|v| rkeys.iter().any(|k| k == v)))
        .collect();
    let action = match state {
        "failing" => "fix-failing-test",
        "planned" => "activate-test",
        "open" => "decide-binding",
        _ if tests.is_empty() => "create-test",
        // The links exist but are all drafts (the flat view counts only non-draft tests).
        _ if tests.iter().all(|t| t.frontmatter.status.as_deref() == Some("draft")) => "activate-test",
        _ => "widen-test",
    };
    let mut doc = json!({
        "requirement": disp_id(req),
        "requirementFile": req.file_path,
        "configuration": config,
        "state": state,
        "action": action,
        "tests": tests.iter().map(|t| json!({ "id": disp_id(t), "status": t.frontmatter.status, "file": t.file_path })).collect::<Vec<_>>(),
    });
    if let Some(a) = peer_repo(&disp_id(req)) {
        doc["repo"] = json!(a);
    }
    if action == "create-test" {
        // REQ-GTI-HW-001 -> TC-GTI-HW: the requirement's area, then the next free number there.
        let id = disp_id(req);
        let area = id.strip_prefix("REQ").unwrap_or(&id).trim_start_matches('-');
        let area = area.rsplit_once('-').map_or(area, |(a, _)| a);
        let prefix = if area.is_empty() { "TC".to_string() } else { format!("TC-{area}") };
        doc["suggestedTestId"] = json!(crate::query::next_id_value(elements, &prefix));
    }
    doc
}

/// The `matrix --json` document for an arbitrary model: the Requirement ×
/// Configuration grid plus the coverage rollup, or the flat fallback when no
/// feature model is present. The single value producer shared by the CLI
/// `matrix --json` output and the MCP `coverage_matrix` tool.
pub fn matrix_json(
    elements: &[RawElement],
    tag: Option<&str>,
    status: Option<&str>,
    gaps_only: bool,
    results: Option<&ResultsData>,
    linked_only: bool,
) -> serde_json::Value {
    let evidence = if linked_only { None } else { results };
    if !variability::is_active(elements) {
        return dormant_json(elements, status, gaps_only);
    }
    let (cfg_sel, grid, coverage) = active_grid(elements, tag, status, gaps_only, evidence);
    let xfer_on = evidence.is_some() && syscribe_model::evidence_transfer::active().on();
    let columns: Vec<String> = cfg_sel.iter().map(|(c, _)| c.clone()).collect();
    let rows: Vec<_> = grid
        .iter()
        .map(|(id, cells)| {
            let mut cell_map = serde_json::Map::new();
            // ADR-SYS-EVXFER-001: with transfer on, every evidenced cell says whether its verdict is direct.
            let mut verdicts = serde_json::Map::new();
            for ((cid, _), s) in cfg_sel.iter().zip(cells) {
                cell_map.insert(cid.clone(), json!(*s));
                let held = xfer_on && cell_withheld(id, cid);
                if xfer_on && (held || matches!(*s, "passing" | "passing*" | "failing")) {
                    let from: Vec<String> = cell_transfers(id, cid).map(|f| f.into_iter().collect()).unwrap_or_default();
                    let mut v = json!({ "direct": *s == "passing" || (from.is_empty()), "transferredFrom": from });
                    // ADR-SYS-EVXFER-002 rule 6: a global pass of a covering TestCase is withheld from this column.
                    if held {
                        v["globalWithheld"] = json!(true);
                    }
                    verdicts.insert(cid.clone(), v);
                }
            }
            let mut row = json!({ "id": id, "cells": cell_map });
            if !verdicts.is_empty() {
                row["verdicts"] = serde_json::Value::Object(verdicts);
            }
            with_repo(row, id)
        })
        .collect();
    // Every cell that needs work, with what to do about it.
    let by_id: std::collections::HashMap<String, &RawElement> =
        elements.iter().filter(|e| is_type(e, ElementType::Requirement)).map(|e| (disp_id(e), e)).collect();
    let mut gaps = Vec::new();
    for (id, cells) in &grid {
        let Some(req) = by_id.get(id) else { continue };
        for ((cid, _), s) in cfg_sel.iter().zip(cells) {
            if matches!(*s, "gap" | "planned" | "failing" | "open") {
                gaps.push(gap_entry(elements, req, s, Some(cid)));
            }
        }
    }
    let mut doc = json!({
        "schemaVersion": SCHEMA_VERSION,
        "columns": columns,
        "rows": rows,
        "gaps": gaps,
        "coverage": coverage.json(),
    });
    if let Some(st) = STAGE.with(|s| *s.borrow()) {
        doc["stage"] = json!(st.name());
    }
    doc
}

/// Collapse the coverage grid to one verdict per requirement (keyed by `disp_id`):
/// `"verified"` | `"planned"` | `"unverified"` | `"na"`. This is the row-collapse
/// (AND across applicable configurations) of the same per-cell classifier that
/// `coverage_matrix` displays, so `coverage` cannot contradict the matrix.
pub fn requirement_rollup(
    elements: &[RawElement],
    results: Option<&ResultsData>,
) -> std::collections::HashMap<String, &'static str> {
    requirement_rollup_detail(elements, results).into_iter().map(|(k, (state, _))| (k, state)).collect()
}

/// [`requirement_rollup`], with whether the requirement is verified by budget analysis alone: every applicable
/// cell is `budget`, none a TestCase (GH #570). `health` reports how many there are.
pub fn requirement_rollup_detail(
    elements: &[RawElement],
    results: Option<&ResultsData>,
) -> std::collections::HashMap<String, (&'static str, bool)> {
    let alias = variability::feature_id_to_qname(elements);
    let pkg = variability::package_conditions(elements);
    // Project over the model's Configurations; a flat model collapses over a
    // single empty selection (every requirement active, no projection). Each configuration is judged
    // on its own evidence (GH #258).
    let cfgs: Vec<(String, BTreeMap<String, bool>)> = if variability::is_active(elements) {
        elements
            .iter()
            .filter(|e| is_type(e, ElementType::Configuration))
            .map(|c| (disp_id(c), variability::canon_selection(&c.frontmatter.feature_selections(), &alias)))
            .collect()
    } else {
        vec![(String::new(), BTreeMap::new())]
    };
    let ids: Vec<String> = cfgs.iter().map(|(id, _)| id.clone()).collect();
    let col_tcs = column_tcs(elements, &pkg, &alias, results, &ids);
    let col_budget = column_budgets(elements, &cfgs);
    let mut out = std::collections::HashMap::new();
    for r in elements.iter().filter(|e| is_type(e, ElementType::Requirement)) {
        let cells: Vec<&'static str> = cfgs
            .iter()
            .zip(col_tcs.iter())
            .zip(col_budget.iter())
            .map(|(((_, sel), tcs), budget)| cell_state(r, sel, &pkg, &alias, tcs, results, &std::collections::HashSet::new(), budget))
            .collect();
        let state = rollup_cells(&cells);
        let by_budget = state == "verified" && cells.iter().filter(|c| **c != "na").all(|c| *c == "budget");
        out.insert(disp_id(r), (state, by_budget));
    }
    out
}

/// AND row-collapse of a requirement's cells over the configurations it applies to.
fn rollup_cells(cells: &[&'static str]) -> &'static str {
    let active: Vec<&str> = cells.iter().copied().filter(|c| *c != "na").collect();
    if active.is_empty() {
        return "na";
    }
    if active.iter().any(|c| *c == "gap" || *c == "failing") {
        return "unverified";
    }
    if active.contains(&"planned") {
        return "planned";
    }
    // `covered`, `passing` and `budget` (verified by budget analysis, GH #570).
    "verified"
}

#[allow(clippy::too_many_arguments)]
fn cmd_matrix_inner(
    elements: &[RawElement],
    json: bool,
    tag: Option<&str>,
    status: Option<&str>,
    gaps_only: bool,
    _features: bool,
    results: Option<&ResultsData>,
    linked_only: bool,
) {
    // REQ-TRS-LINKTYPE-006 — a `coverage = true` user-defined link extending
    // verifies/satisfies/derivedFrom counts as that base link in the grid
    // (read-only report; the vocabulary installed by the loaded config).
    let cov = syscribe_model::link_types::coverage_view(elements, &syscribe_model::link_types::active());
    let elements: &[RawElement] = &cov;
    // Executed-evidence refinement applies only when a results sidecar is loaded
    // and the caller did not force the linked-only view (issue #21).
    let evidence = if linked_only { None } else { results };
    if !variability::is_active(elements) {
        cmd_matrix_dormant(elements, json, status, gaps_only);
        return;
    }

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&matrix_json(
                elements, tag, status, gaps_only, results, linked_only
            ))
            .unwrap()
        );
        return;
    }

    let (cfg_sel, grid, coverage) = active_grid(elements, tag, status, gaps_only, evidence);

    // Text grid. "passing" → ✓ (covered + passing evidence); "covered" → ✓ when
    // no executed evidence is in play, else ▣ (covered but not passing).
    let glyph = |s: &str| match s {
        "passing" => "✓",
        // Passing on evidence transferred from another Configuration (ADR-SYS-EVXFER-001).
        "passing*" => "✓*",
        "covered" => {
            if evidence.is_some() {
                "▣"
            } else {
                "✓"
            }
        }
        "planned" => "▢",
        // Covered by a non-draft TestCase whose latest verdict is fail: the
        // requirement IS covered, just not passing — same ▣ glyph as an
        // evidence-less "covered" cell, and visually distinct from a true gap.
        "failing" => "▣",
        "gap" => "✗",
        // Verified by budget analysis, not a TestCase (GH #570).
        "budget" => "budget",
        // Not decidable at the viewed stage (matrix --stage).
        "open" => "?",
        _ => "—",
    };
    println!("# Coverage Matrix ({} requirements × {} configurations)", grid.len(), cfg_sel.len());
    println!();
    print!("| Requirement |");
    for (cid, _) in &cfg_sel {
        print!(" {} |", cid);
    }
    println!();
    print!("|---|");
    for _ in &cfg_sel {
        print!("---|");
    }
    println!();
    for (id, cells) in &grid {
        print!("| {} |", row_label(id));
        for s in cells {
            print!(" {} |", glyph(s));
        }
        println!();
    }
    println!();
    let open_note = if STAGE.with(|s| s.borrow().is_some()) { " · ? not yet decided at this stage" } else { "" };
    let budget_note = if grid.iter().any(|(_, cells)| cells.contains(&"budget")) { " · budget verified by budget analysis, not a TestCase" } else { "" };
    if evidence.is_some() {
        let xfer_note = if grid.iter().any(|(_, cells)| cells.contains(&"passing*")) { " · ✓* passing on evidence transferred from another Configuration" } else { "" };
        println!("Legend: ✓ covered, passing · ▣ covered, not passing · ✗ gap · — N/A{xfer_note}{budget_note}{open_note}");
        // Name the sources of every cell that rests on transfer (ADR-SYS-EVXFER-001 rule 8).
        let mut notes = Vec::new();
        for (id, cells) in &grid {
            for ((cid, _), s) in cfg_sel.iter().zip(cells) {
                if *s == "passing*" {
                    if let Some(from) = cell_transfers(id, cid) {
                        notes.push(format!("{id} @ {cid}: transferred from {}", from.into_iter().collect::<Vec<_>>().join(", ")));
                    }
                }
            }
        }
        if !notes.is_empty() {
            println!();
            println!("\\* Passing on transferred evidence (`results transfer --config <C>` explains each):");
            for n in notes {
                println!("- {n}");
            }
        }
    } else {
        println!("Legend: ✓ covered · ✗ gap · — N/A{budget_note}{open_note}");
    }
    println!();
    coverage.print_footer();
}

/// Plain (unweighted) coverage rollup: per-configuration and overall
/// `covered / applicable`, where `applicable = covered + gap` (N/A excluded).
/// Follow-up: SIL-weighted coverage is intentionally not implemented here.
///
/// This is the single coverage definition shared by `matrix` and `audit`
/// (REQ-TRS-OUT-013): build it via [`Coverage::rollup`] rather than duplicating
/// the covered/gap/N-A computation.
pub struct Coverage {
    per_config: Vec<(String, u32, u32)>, // (cfg id, covered, applicable)
    overall_covered: u32,
    overall_applicable: u32,
    /// True when no feature model is present and this is the flat
    /// requirement→TestCase coverage view (a single synthetic column).
    flat: bool,
}

impl Coverage {
    fn compute(
        cfg_sel: &[(String, BTreeMap<String, bool>)],
        grid: &[(String, Vec<&'static str>)],
    ) -> Coverage {
        let mut per_config: Vec<(String, u32, u32)> = Vec::with_capacity(cfg_sel.len());
        let (mut overall_covered, mut overall_applicable) = (0u32, 0u32);
        for (col, (cid, _)) in cfg_sel.iter().enumerate() {
            let (mut covered, mut applicable) = (0u32, 0u32);
            for (_, cells) in grid {
                match cells[col] {
                    // Coverage counts linked coverage (issue #21 leaves the
                    // footer semantics unchanged): both "covered" and "passing"
                    // are covered/applicable.
                    "covered" | "passing" | "passing*" | "budget" => {
                        covered += 1;
                        applicable += 1;
                    }
                    // Applicable but not (yet) covered.
                    "gap" | "planned" | "failing" => applicable += 1,
                    _ => {}
                }
            }
            overall_covered += covered;
            overall_applicable += applicable;
            per_config.push((cid.clone(), covered, applicable));
        }
        Coverage { per_config, overall_covered, overall_applicable, flat: false }
    }

    /// Coverage rollup for an arbitrary model, reusing the exact `matrix`
    /// computation (REQ-TRS-OUT-013). When a feature model is active this is the
    /// per-`Configuration` covered/gap/N-A grid; otherwise it is the flat
    /// requirement→TestCase view (one synthetic `overall` column). `results` /
    /// `linked_only` mirror the `matrix` evidence semantics (issue #21) but do
    /// not affect the covered/applicable counts.
    pub fn rollup(
        elements: &[RawElement],
        results: Option<&ResultsData>,
        linked_only: bool,
    ) -> Coverage {
        let evidence = if linked_only { None } else { results };
        if !variability::is_active(elements) {
            return Self::rollup_flat(elements);
        }

        let mut configs: Vec<&RawElement> = elements
            .iter()
            .filter(|e| is_type(e, ElementType::Configuration))
            .collect();
        configs.sort_by_key(|e| disp_id(e));
        let feat_alias = variability::feature_id_to_qname(elements);
        let cfg_sel: Vec<(String, BTreeMap<String, bool>)> = configs
            .iter()
            .map(|c| (disp_id(c), variability::canon_selection(&c.frontmatter.feature_selections(), &feat_alias)))
            .collect();

        let mut reqs: Vec<&RawElement> = elements
            .iter()
            .filter(|e| is_type(e, ElementType::Requirement))
            .collect();
        sort_reqs_by_display_order(&mut reqs);

        let pkg = variability::package_conditions(elements);
        let ids: Vec<String> = cfg_sel.iter().map(|(id, _)| id.clone()).collect();
        let col_tcs = column_tcs(elements, &pkg, &feat_alias, evidence, &ids);
        let col_budget = column_budgets(elements, &cfg_sel);

        let grid: Vec<(String, Vec<&'static str>)> = reqs
            .iter()
            .map(|r| {
                let cells: Vec<&'static str> = cfg_sel
                    .iter()
                    .zip(col_tcs.iter())
                    .zip(col_budget.iter())
                    .map(|(((_, sel), tcs), budget)| cell_state(r, sel, &pkg, &feat_alias, tcs, evidence, &std::collections::HashSet::new(), budget))
                    .collect();
                (disp_id(r), cells)
            })
            .collect();

        Self::compute(&cfg_sel, &grid)
    }

    /// Flat fallback rollup (no feature model): every requirement is applicable;
    /// covered when a non-draft TestCase verifies it or the budget roll-up does (GH #570). A single synthetic column.
    fn rollup_flat(elements: &[RawElement]) -> Coverage {
        let budget = flat_budget(elements);
        let reqs: Vec<&RawElement> = elements
            .iter()
            .filter(|e| is_type(e, ElementType::Requirement))
            .collect();
        let tcs: Vec<Vec<String>> = elements
            .iter()
            .filter(|e| is_type(e, ElementType::TestCase))
            .filter(|e| e.frontmatter.status.as_deref() != Some("draft"))
            .map(|e| e.frontmatter.verifies.clone().unwrap_or_default())
            .collect();
        let mut covered = 0u32;
        let mut applicable = 0u32;
        for r in &reqs {
            applicable += 1;
            let rkeys = keys(r);
            if tcs.iter().any(|ver| ver.iter().any(|v| rkeys.iter().any(|k| k == v))) || budget.contains(&disp_id(r)) {
                covered += 1;
            }
        }
        Coverage {
            per_config: Vec::new(),
            overall_covered: covered,
            overall_applicable: applicable,
            flat: true,
        }
    }

    /// True when this is the flat (no-feature-model) coverage view.
    pub fn is_flat(&self) -> bool {
        self.flat
    }

    /// Per-configuration rows: `(configuration id, covered, applicable)`.
    pub fn per_config(&self) -> &[(String, u32, u32)] {
        &self.per_config
    }

    /// Overall `(covered, applicable)` across all applicable cells.
    pub fn overall(&self) -> (u32, u32) {
        (self.overall_covered, self.overall_applicable)
    }

    /// Public JSON view of the rollup (shared shape with `matrix --json`).
    pub fn json(&self) -> serde_json::Value {
        self.to_json()
    }

    /// Percentage helper exposed for reuse: `covered*100/applicable` to one
    /// decimal, or `None` when nothing is applicable.
    pub fn percent(covered: u32, applicable: u32) -> Option<f64> {
        Self::pct(covered, applicable)
    }

    /// pct = covered*100/applicable rounded to one decimal, or None when applicable == 0.
    fn pct(covered: u32, applicable: u32) -> Option<f64> {
        if applicable == 0 {
            None
        } else {
            Some((f64::from(covered) * 1000.0 / f64::from(applicable)).round() / 10.0)
        }
    }

    fn to_json(&self) -> serde_json::Value {
        let mut per = serde_json::Map::new();
        for (cid, covered, applicable) in &self.per_config {
            per.insert(
                cid.clone(),
                json!({
                    "covered": covered,
                    "applicable": applicable,
                    "pct": Self::pct(*covered, *applicable),
                }),
            );
        }
        json!({
            "perConfig": per,
            "overall": {
                "covered": self.overall_covered,
                "applicable": self.overall_applicable,
                "pct": Self::pct(self.overall_covered, self.overall_applicable),
            },
        })
    }

    fn fmt_pct(p: Option<f64>) -> String {
        p.map_or_else(|| "n/a".to_string(), |v| format!("{v:.1}%"))
    }

    fn print_footer(&self) {
        println!("Coverage (covered / applicable; N/A excluded):");
        for (cid, covered, applicable) in &self.per_config {
            println!(
                "  {cid}: {covered}/{applicable} ({})",
                Self::fmt_pct(Self::pct(*covered, *applicable))
            );
        }
        println!(
            "  Overall: {}/{} ({})",
            self.overall_covered,
            self.overall_applicable,
            Self::fmt_pct(Self::pct(self.overall_covered, self.overall_applicable))
        );
    }
}

/// Dormant fallback: no feature model is linked, so emit the flat
/// requirement→testcase coverage view with a clear notice.
fn cmd_matrix_dormant(
    elements: &[RawElement],
    json: bool,
    status: Option<&str>,
    gaps_only: bool,
) {
    let mut reqs: Vec<&RawElement> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::Requirement))
        .filter(|e| status.is_none_or(|s| e.frontmatter.status.as_deref() == Some(s)))
        .collect();
    sort_reqs_by_display_order(&mut reqs);

    let tcs: Vec<Vec<String>> = elements
        .iter()
        .filter(|e| is_type(e, ElementType::TestCase))
        .filter(|e| e.frontmatter.status.as_deref() != Some("draft"))
        .map(|e| e.frontmatter.verifies.clone().unwrap_or_default())
        .collect();

    let verified_by = |r: &RawElement| -> bool {
        let rkeys = keys(r);
        tcs.iter()
            .any(|ver| ver.iter().any(|v| rkeys.iter().any(|k| k == v)))
    };

    // Flat view: every requirement is "applicable" (no N/A dimension). A row is
    // covered, verified by budget analysis (GH #570) or a gap; `--gaps-only` keeps only the gap rows.
    let budget = flat_budget(elements);
    let grid: Vec<(String, &str)> = reqs
        .iter()
        .map(|r| {
            let id = disp_id(r);
            let state = if verified_by(r) {
                "✓"
            } else if budget.contains(&id) {
                "budget"
            } else {
                "✗"
            };
            (id, state)
        })
        .filter(|(_, st)| !gaps_only || *st == "✗")
        .collect();

    let covered = grid.iter().filter(|(_, st)| *st != "✗").count() as u32;
    let applicable = grid.len() as u32;
    let pct = Coverage::pct(covered, applicable);

    if json {
        println!("{}", serde_json::to_string_pretty(&dormant_json(elements, status, gaps_only)).unwrap());
        return;
    }

    println!("No feature model present — falling back to flat requirement/testcase coverage.");
    println!();
    println!("| Requirement | Covered |");
    println!("|---|---|");
    for (id, st) in &grid {
        println!("| {} | {} |", row_label(id), st);
    }
    println!();
    if grid.iter().any(|(_, st)| *st == "budget") {
        println!("Legend: ✓ covered · budget verified by budget analysis, not a TestCase · ✗ gap");
        println!();
    }
    println!("Coverage (covered / applicable):");
    println!("  Overall: {covered}/{applicable} ({})", Coverage::fmt_pct(pct));
}
