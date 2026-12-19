---
id: TC-TRS-NAV-002
type: TestCase
testLevel: L2
status: active
name: "Verify impact, impact --files, check-staged and follow walk element-level and inline typedBy."
verifies:
  - REQ-TRS-NAV-002
sourceFile: repo:crates/syscribe/tests/typedby_impact.rs
testFunctions:
  - typedby_model_validates_clean
  - impact_walks_element_level_and_inline_typed_by
  - follow_walks_typed_by_and_typed_usages
  - typed_usages_is_a_reserved_link_name
  - impact_files_and_check_staged_share_typed_by
---

```gherkin
Feature: typedBy is an impact edge (TC-TRS-NAV-002)

  Scenario: Impact walks typedBy
    Given a definition typed by a part, by a part with a relative typedBy, and by an inline feature of a definition
    When impact runs downstream from the definition
    Then all three usages are reached via typedUsages
    And --kinds typedBy selects them and --kinds supertype leaves them out
    And impact upstream from a usage reaches the definition via typedBy

  Scenario: Follow walks typedBy and typedUsages
    When follow typedUsages runs on the definition and follow typedBy on the inline user
    Then the usages and the definition are reached

  Scenario: typedUsages is reserved
    Given a link type whose inverse is typedUsages
    Then validate reports W630

  Scenario: impact --files and check-staged share typedBy
    Given a git repository in which the definition's file changed
    When impact --files and check-staged run
    Then the usages are reached via typedUsages and checked as dependants
```
