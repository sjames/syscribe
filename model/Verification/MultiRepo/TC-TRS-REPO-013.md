---
id: TC-TRS-REPO-013
type: TestCase
testLevel: L3
status: active
name: "Verify the remaining MCP tools include peer elements: list_by_type and coverage repos flag, search_text, follow, context, tree, children, graph_query"
sourceFile: repo:crates/syscribe/tests/mcp_peer_view_more.rs
testFunctions:
  - mcp_list_by_type_repos_flag_adds_peer_board_with_repo
  - mcp_search_text_includes_peer_matches_with_repo
  - mcp_follow_on_peer_requirement_names_local_verifier
  - mcp_context_on_peer_requirement_names_local_verifier
  - mcp_tree_children_graph_query_on_peer_element_report_local_referrers
  - mcp_coverage_tools_repos_flag_adds_peer_requirements
  - mcp_tool_schemas_advertise_the_repos_flag
  - mcp_peer_start_without_repos_stays_unresolved
verifies:
  - REQ-TRS-REPO-011
---

Rust integration tests against temp copies of `qual/fixtures/TC-TRS-REPO` (GH #548).

```gherkin
Feature: Verify the remaining MCP tools include peer elements: list_by_type and coverage repos flag, search_text, follow, context, tree, children, graph_query
  Scenario: peer elements are included read-only
    Given the clean hub mounting the sensing peer
    When the tool is asked about a peer element, or with the opt-in repos flag
    Then peer elements appear tagged with repo sensing
    And without the flag or without [repos] the output is unchanged
```
