---
id: TC-TRS-REPO-014
type: TestCase
testLevel: L3
status: active
name: "Verify LSP references and workspace symbols include peer elements and rename stays refused"
sourceFile: repo:crates/syscribe/tests/lsp_peer_view_more.rs
testFunctions:
  - lsp_references_on_cross_repo_reference_returns_local_locations
  - lsp_workspace_symbol_includes_peer_element_with_repo_label
  - lsp_rename_on_peer_element_is_refused_as_read_only
verifies:
  - REQ-TRS-REPO-011
---

Rust integration tests against temp copies of `qual/fixtures/TC-TRS-REPO` (GH #548).

```gherkin
Feature: Verify LSP references and workspace symbols include peer elements and rename stays refused
  Scenario: peer elements are included read-only
    Given the clean hub mounting the sensing peer
    When the tool is asked about a peer element, or with the opt-in repos flag
    Then peer elements appear tagged with repo sensing
    And without the flag or without [repos] the output is unchanged
```
