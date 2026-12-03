//! Shared requirement-verification coverage computation.
//!
//! Extracted from the MCP `coverage` tool so the `export-html` coverage report
//! and the MCP tool agree on one partition. Mirrors W300/W305 (non-draft
//! gating): a leaf requirement is a gap when it is non-draft and has no
//! verifying TestCase; a parent (one with `derivedChildren`) needs at least one
//! integration-level (L3/L4/L5) verifying TestCase.

use syscribe_model::element::RawElement;
use syscribe_model::resolver::Resolver;
use syscribe_model::results::ResultsData;
use syscribe_model::validator::ValidationResult;

/// One requirement listed in a coverage partition.
pub struct CoverageEntry {
    pub qname: String,
    pub id: Option<String>,
    pub name: Option<String>,
    /// Number of derived children — `Some` only for parent entries.
    pub child_count: Option<usize>,
    /// The `[repos]` alias of a peer requirement (`coverage --repos`, GH #543); `None` for a local one.
    pub repo: Option<String>,
}

/// The requirement-verification coverage partition over a model.
pub struct CoverageSummary {
    /// Requirements counted as verified (a leaf covered by a non-draft TestCase in
    /// every applicable configuration, or a parent with an integration-level TestCase).
    pub verified_count: u64,
    /// Non-draft leaf requirements with a verification gap (no TestCase, or failing).
    pub unverified_leaves: Vec<CoverageEntry>,
    /// Non-draft leaf requirements linked only by draft TestCases (verification intent).
    pub planned: Vec<CoverageEntry>,
    /// Non-draft parent requirements lacking an integration-level (L3+) TestCase.
    pub parents_missing_integration: Vec<CoverageEntry>,
    /// Active TestCases that no PlanningItem's `evidence: - ref:` names (GH #456; the `W319` set).
    pub testcases_without_planning_evidence: Vec<CoverageEntry>,
    /// `coverage --repos` (GH #543): every peer requirement a local element references, with its state —
    /// `verified`, `planned`, `unverified`, `na` (a leaf) or `verified`, `missing-integration-test` (a parent).
    /// `None` without `--repos`.
    pub peer_requirements: Option<Vec<(CoverageEntry, &'static str)>>,
}

/// The coverage summary as JSON — the document of the MCP `coverage` tool and of `coverage --json`.
pub fn summary_json(summary: &CoverageSummary) -> serde_json::Value {
    use serde_json::json;
    // `"repo"` only on a peer requirement (`--repos`), so the local document is unchanged.
    let one = |e: &CoverageEntry| {
        let mut v = json!({ "qname": e.qname, "id": e.id, "name": e.name });
        if let Some(r) = &e.repo {
            v["repo"] = json!(r);
        }
        v
    };
    let entries = |v: &[CoverageEntry]| -> Vec<serde_json::Value> { v.iter().map(one).collect() };
    let parents: Vec<serde_json::Value> = summary
        .parents_missing_integration
        .iter()
        .map(|e| {
            let mut v = one(e);
            v["childCount"] = json!(e.child_count.unwrap_or(0));
            v
        })
        .collect();
    let mut doc = json!({
        "verifiedCount": summary.verified_count,
        "unverifiedLeaves": entries(&summary.unverified_leaves),
        "planned": entries(&summary.planned),
        "parentsMissingIntegrationTest": parents,
        "testCasesWithoutPlanningEvidence": entries(&summary.testcases_without_planning_evidence),
    });
    if let Some(peers) = &summary.peer_requirements {
        doc["peerRequirements"] = peers
            .iter()
            .map(|(e, state)| {
                let mut v = one(e);
                v["state"] = json!(state);
                v
            })
            .collect();
    }
    doc
}

/// `coverage [--json]` — the model-wide coverage summary (the MCP `coverage` tool's document).
/// `result` must come from `validate_with_config` over the same `elements`. Returns the exit code.
pub fn cmd_coverage_summary(elements: &[RawElement], result: &ValidationResult, results: Option<&ResultsData>, json: bool) -> i32 {
    print_summary(&coverage_summary(elements, result, results), json)
}

/// `coverage --repos [--json]` (GH #543, REQ-TRS-REPO-010): [`cmd_coverage_summary`] over the composed view
/// ([`crate::peercov::compose`]), with the peer requirements tagged and listed in their own section.
pub fn cmd_coverage_summary_composed(
    elements: &[RawElement],
    result: &ValidationResult,
    results: Option<&ResultsData>,
    json: bool,
    composed: &crate::peercov::Composed,
) -> i32 {
    print_summary(&coverage_summary_with(elements, result, results, Some(composed)), json)
}

fn print_summary(s: &CoverageSummary, json: bool) -> i32 {
    if json {
        println!("{}", serde_json::to_string_pretty(&summary_json(s)).unwrap_or_default());
        return 0;
    }
    let label = |e: &CoverageEntry| {
        let l = match (&e.id, &e.name) {
            (Some(id), Some(n)) => format!("{id}  {n}"),
            (Some(id), None) => id.clone(),
            _ => e.qname.clone(),
        };
        match &e.repo {
            Some(r) => format!("{l} {}", crate::peercov::tag(r)),
            None => l,
        }
    };
    println!("# Coverage\n");
    println!("{} requirement(s) verified.", s.verified_count);
    for (title, list) in [
        ("Unverified leaf requirements", &s.unverified_leaves),
        ("Leaf requirements with only draft TestCases", &s.planned),
        ("Parent requirements without an integration-level (L3-L5) TestCase", &s.parents_missing_integration),
        ("Active TestCases that no PlanningItem's evidence names", &s.testcases_without_planning_evidence),
    ] {
        println!("\n## {title} ({})", list.len());
        for e in list.iter() {
            println!("- {}", label(e));
        }
    }
    if let Some(peers) = &s.peer_requirements {
        println!("\n## Peer requirements referenced by local elements ({})", peers.len());
        for (e, state) in peers {
            println!("- {}: {state}", label(e));
        }
    }
    0
}

/// Compute the coverage partition. `result` must come from
/// `validate_with_config` over the same `elements`.
pub fn coverage_summary(
    elements: &[RawElement],
    result: &ValidationResult,
    results: Option<&ResultsData>,
) -> CoverageSummary {
    coverage_summary_with(elements, result, results, None)
}

/// [`coverage_summary`] over the `--repos` composed view `composed` (GH #543, REQ-TRS-REPO-011): `elements` is the
/// reporting view of `composed.elements` and `result` validates `composed.elements`. Used by the MCP `coverage` tool,
/// `stats --repos` and `export-html --repos`.
pub fn coverage_summary_composed(
    elements: &[RawElement],
    result: &ValidationResult,
    results: Option<&ResultsData>,
    composed: &crate::peercov::Composed,
) -> CoverageSummary {
    coverage_summary_with(elements, result, results, Some(composed))
}

/// [`coverage_summary`] over a `--repos` composed view (GH #543): a peer requirement is graded like a local one, from
/// local evidence, and is a parent when it has derived children in its own peer model or among the local requirements.
fn coverage_summary_with(
    elements: &[RawElement],
    result: &ValidationResult,
    results: Option<&ResultsData>,
    composed: Option<&crate::peercov::Composed>,
) -> CoverageSummary {
    let resolver = Resolver::new(elements);
    // Leaves are classified by the unified per-cell classifier collapsed per
    // requirement (so `coverage` cannot contradict `coverage_matrix`).
    let rollup = crate::matrix::requirement_rollup(elements, results);
    let mut verified_count = 0u64;
    let mut unverified_leaves = Vec::new();
    let mut planned = Vec::new();
    let mut parents_missing_integration = Vec::new();

    let peer = |e: &RawElement| composed.and_then(|c| c.peer(&e.qualified_name));
    let mut peer_requirements: Vec<(CoverageEntry, &'static str)> = Vec::new();
    let entry = |e: &RawElement, child_count: Option<usize>| CoverageEntry {
        qname: peer(e).map_or_else(|| e.qualified_name.clone(), |p| p.display.clone()),
        id: e.frontmatter.id.clone(),
        name: e.frontmatter.name.clone(),
        child_count,
        repo: peer(e).map(|p| p.alias.clone()),
    };

    for e in elements {
        if !Resolver::is_native_requirement(e) {
            continue;
        }
        let id = e.frontmatter.id.as_deref().unwrap_or("");
        // Parent ⇔ it has non-empty derivedChildren (two-level model / W305).
        let child_count = result.derived_children.get(id).map(|c| c.len()).unwrap_or(0);
        let has_children = child_count > 0 || peer(e).is_some_and(|p| p.peer_parent);

        // Gaps are reported only for non-draft requirements (mirror W300/W305,
        // which are suppressed on draft / planned work).
        let reportable = matches!(
            e.frontmatter.status.as_deref(),
            Some("approved") | Some("implemented") | Some("verified")
        );

        if has_children {
            // Parent: needs an integration-level (L3/L4/L5) verifying TestCase.
            let has_integration_tc = result.verified_by.get(id).is_some_and(|tcs| {
                tcs.iter().any(|tc_id| {
                    resolver
                        .resolve_ref(elements, tc_id)
                        .and_then(|tc| tc.frontmatter.test_level.as_deref())
                        .is_some_and(|lvl| matches!(lvl, "L3" | "L4" | "L5"))
                })
            });
            let verified = has_integration_tc || result.rolled_up.contains(id);
            if peer(e).is_some() {
                peer_requirements.push((entry(e, Some(child_count)), if verified { "verified" } else { "missing-integration-test" }));
            }
            if verified {
                verified_count += 1;
            } else if reportable {
                parents_missing_integration.push(entry(e, Some(child_count)));
            }
        } else {
            // Leaf: row-collapse of the matrix classifier.
            let key = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
            let state = rollup.get(&key).copied().unwrap_or("na");
            if peer(e).is_some() {
                peer_requirements.push((entry(e, None), state));
            }
            match state {
                "verified" => verified_count += 1,
                "planned" if reportable => planned.push(entry(e, None)),
                "unverified" if reportable => unverified_leaves.push(entry(e, None)),
                _ => {} // planned/unverified on a draft req, or na: not reported
            }
        }
    }

    let testcases_without_planning_evidence = syscribe_model::planning_evidence::testcases_without_planning_evidence(elements, &resolver)
        .into_iter()
        .map(|e| entry(e, None))
        .collect();

    CoverageSummary {
        peer_requirements: composed.map(|_| peer_requirements),
        testcases_without_planning_evidence,
        verified_count,
        unverified_leaves,
        planned,
        parents_missing_integration,
    }
}
