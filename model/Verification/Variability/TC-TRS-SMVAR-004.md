---
type: TestCase
id: TC-TRS-SMVAR-004
name: "A feature condition on a sub-state or transition is read from SysML text and written back"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/state_entry_conditions.rs
testFunctions:
  - the_condition_round_trips_through_sysml_text
verifies:
  - REQ-TRS-SMVAR-004
tags:
  - variability
  - state-machine
  - sysmlv2
---

Run with `cargo test -p syscribe --test state_entry_conditions`.

```gherkin
Feature: Conditions on sub-states and transitions in SysML text (TC-TRS-SMVAR-004)

  Scenario: The annotation is read
    Given a submodel whose state "closing" and whose timed transition to it carry @SyscribeFeature for F::AutoClose
    When the model is validated and simulated for each configuration
    Then W543 counts no "@SyscribeFeature with no effect"
    And the product without the feature stays in "open" and the product with it reaches "closing"

  Scenario: Export writes the conditions back
    Given the native door machine of TC-TRS-SMVAR-001
    When the package is exported as SysML and the text is read as a submodel
    Then no behaviour entry is degraded to a comment and the text carries the annotation twice
    And the diff of the two configurations lists the same sub-state and transition

  Scenario: A condition that is a list has no text form
    Given the sub-state's appliesWhen written as a list
    When the package is exported
    Then one behaviour entry is degraded to a comment
```
