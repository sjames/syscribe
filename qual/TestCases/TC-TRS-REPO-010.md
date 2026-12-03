---
id: TC-TRS-REPO-010
type: TestCase
testLevel: L3
status: active
name: "Verify the web API and detail panel show peer elements read-only and refuse writes"
sourceFile: repo:crates/syscribe-server/tests/peer_view.rs
testFunctions:
  - api_element_returns_peer_requirement_by_stable_id
  - api_element_returns_peer_part_by_mount_path_and_peer_qname
  - api_element_local_element_json_has_no_peer_keys
  - ui_detail_renders_peer_element_read_only_without_edit_controls
  - ui_detail_local_element_keeps_edit_controls_and_no_repo_tag
  - write_routes_refuse_peer_element
  - without_repos_a_peer_reference_is_not_found
verifies:
  - REQ-TRS-REPO-008
---

Rust integration tests against temp copies of `qual/fixtures/TC-TRS-REPO` (GH #545).

```gherkin
Feature: Verify the web API and detail panel show peer elements read-only and refuse writes
  Scenario: peer elements resolve read-only with their repo
    Given the clean hub mounting the sensing peer
    When the front end is asked for a peer element
    Then it returns or shows the peer element tagged with repo sensing
    And a write to it is refused
```
