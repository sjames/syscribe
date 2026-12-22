---
type: TestCase
id: TC-TRS-CFGVAL-010
name: "E216 only for an explicitly deselected mandatory feature"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/effective_selection.rs
testFunctions:
  - an_unnamed_mandatory_member_is_not_e216
  - an_explicitly_deselected_mandatory_feature_is_e216
  - feature_check_deep_judges_the_same_effective_selection
verifies:
  - REQ-TRS-CFGVAL-009
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test effective_selection`. Fixtures:
`crates/syscribe/tests/fixtures/effective_selection/model`, `.../staged` and `.../default_value`.

```gherkin
Feature: E216 narrows (TC-TRS-CFGVAL-010)

  Scenario: an unnamed mandatory member
    Given Configurations that do not name the mandatory Brakes or Nav::Gps
    When validate runs
    Then no E216 is raised on them

  Scenario: an explicit false
    Given a Configuration that writes Nav::Gps false, one that writes Brakes false and an heir of the first
    Then each gets E216, the heir naming the ancestor
    And feature-check --deep lists exactly these three as invalid
```
