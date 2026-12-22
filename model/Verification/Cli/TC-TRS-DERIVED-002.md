---
id: TC-TRS-DERIVED-002
type: TestCase
testLevel: L2
status: active
name: "Verify: a bare name in a derived parameter's expression is a sibling parameter of the same feature, computed per Configuration by every consumer"
verifies:
  - REQ-TRS-DERIVED-001
sourceFile: repo:crates/syscribe/tests/derived_calcs.rs
testFunctions:
  - a_bare_sibling_name_is_evaluated_per_configuration_everywhere
  - a_bare_sibling_derived_value_is_range_checked_and_constrained
  - residual_judges_a_constraint_on_a_bare_sibling_derived_value
---

GH #634. §9.7 evaluates a `derivedFrom:` expression "in the context of other parameters of the same
feature": a bare name there is a sibling parameter. These tests check that every per-Configuration
consumer of derived values reads it that way.

```gherkin
Feature: A bare sibling name in derivedFrom is computed per Configuration (TC-TRS-DERIVED-002)

  Scenario: Every consumer computes a derived value that names a sibling by its bare name
    Given a feature with "slotMiB" defaulting to 1000, "halfMiB" derived from "slotMiB / 2" and "quarterMiB" derived from "halfMiB / 2"
    And a Configuration that selects the feature
    When "show", "export --resolved", "build-config" and a feature-parameter placeholder are read for the Configuration
    Then each gives "halfMiB" as 500 and "quarterMiB" as 250
    And validate raises no E248 or E249 for them

  Scenario: The derived value is range-checked and read by a parameter constraint
    Given "quarterMiB" has range "0..200" and a parameterConstraint "halfMiB <= 400"
    When feature-check runs
    Then E249 reports "quarterMiB" = 250 outside its range and the constraint fails
    And a cycle written with bare names is E207, while "Features::Other.b" is not read as the sibling "b"

  Scenario: residual judges a constraint on a bare-sibling derived value
    Given a staged Configuration leaving "gain" (range 1..10) open and "doubled" derived from "gain * 2"
    When residual --json runs for it
    Then the constraint "doubled <= 15" is breakable with "gain" above 7.5 as the example, not unknown
```
