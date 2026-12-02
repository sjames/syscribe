---
id: TC-TRS-REPO-008
type: TestCase
testLevel: L3
status: active
name: "Verify the MCP server resolves, searches and traces peer elements read-only"
sourceFile: repo:crates/syscribe/tests/mcp_peer_view.rs
testFunctions:
  - mcp_get_element_returns_peer_requirement_by_stable_id
  - mcp_get_element_returns_peer_part_by_mount_path
  - mcp_get_element_local_element_has_no_repo_tag
  - mcp_check_ref_resolves_peer_element
  - mcp_search_includes_peer_elements_with_repo
  - mcp_trace_and_evidence_on_peer_requirement_list_local_verifiers
  - mcp_impact_and_neighbors_on_peer_element_reach_local_referrers
  - mcp_write_tool_refuses_peer_element
  - mcp_without_repos_a_peer_id_stays_unresolved
verifies:
  - REQ-TRS-REPO-008
---

Rust integration tests against temp copies of `qual/fixtures/TC-TRS-REPO` (GH #545).

```gherkin
Feature: Verify the MCP server resolves, searches and traces peer elements read-only
  Scenario: peer elements resolve read-only with their repo
    Given the clean hub mounting the sensing peer
    When the front end is asked for a peer element
    Then it returns or shows the peer element tagged with repo sensing
    And a write to it is refused
```
