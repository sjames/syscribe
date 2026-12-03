---
id: TC-TRS-REPO-015
type: TestCase
testLevel: L3
status: active
name: "Verify export-html and stats --repos add peer requirements and are unchanged without the flag"
sourceFile: repo:crates/syscribe/tests/multi_repo_export_stats.rs
testFunctions:
  - stats_json_repos_adds_peer_requirements_to_the_coverage_rollup
  - stats_without_repos_is_unchanged
  - export_html_repos_lists_peer_requirements_on_the_coverage_page
  - export_html_without_repos_is_unchanged
verifies:
  - REQ-TRS-REPO-011
---

Rust integration tests against temp copies of `qual/fixtures/TC-TRS-REPO` (GH #548).

```gherkin
Feature: Verify export-html and stats --repos add peer requirements and are unchanged without the flag
  Scenario: peer elements are included read-only
    Given the clean hub mounting the sensing peer
    When the tool is asked about a peer element, or with the opt-in repos flag
    Then peer elements appear tagged with repo sensing
    And without the flag or without [repos] the output is unchanged
```
