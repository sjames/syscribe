---
id: TC-TRS-REPO-009
type: TestCase
testLevel: L3
status: active
name: "Verify the language server goes to and hovers peer elements and never marks them unresolved"
sourceFile: repo:crates/syscribe/tests/lsp_peer_view.rs
testFunctions:
  - lsp_definition_on_cross_repo_reference_targets_peer_file
  - lsp_hover_on_cross_repo_reference_shows_peer_element_with_repo_tag
  - lsp_peer_reference_not_reported_unresolved_in_diagnostics
  - lsp_semantic_tokens_do_not_mark_peer_feature_unresolved
verifies:
  - REQ-TRS-REPO-008
---

Rust integration tests against temp copies of `qual/fixtures/TC-TRS-REPO` (GH #545).

```gherkin
Feature: Verify the language server goes to and hovers peer elements and never marks them unresolved
  Scenario: peer elements resolve read-only with their repo
    Given the clean hub mounting the sensing peer
    When the front end is asked for a peer element
    Then it returns or shows the peer element tagged with repo sensing
    And a write to it is refused
```
