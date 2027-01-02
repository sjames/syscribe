---
type: TestCase
id: TC-TRS-SCHEMA-004
name: "W047 fires on an unrecognized key inside a subStates: or transitions: entry"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/src/state_keys.rs
testFunctions:
  - applies_when_on_a_transition_is_reported_with_the_workaround
  - recognised_keys_raise_nothing
  - unknown_keys_are_named_by_their_entry
  - other_element_types_are_not_checked
tags:
  - schema
  - validation
  - state-machine
verifies:
  - REQ-TRS-SCHEMA-004
---

Run with `cargo test -p syscribe-model --lib state_keys`; the command-line behaviour (`validate`,
`validate --config`, `--deny W047`) with `cargo test -p syscribe --test state_entry_keys`.

```gherkin
Feature: Unrecognized keys inside subStates: and transitions: entries warn

  Scenario: appliesWhen on a transition is reported with the workaround
    Given a StateDef whose sub-state "open" has a second transition to "closed" that declares "appliesWhen: Features::AutoClose"
    When the model is validated
    Then a W047 warning names the key "appliesWhen" and the transition "open → closed (transitions[1] of sub-state 'open')"
    And the message says the transition stays in every product and names a StateDef of its own as the place for the condition

  Scenario: Recognized keys raise nothing
    Given sub-states and transitions that use every documented key, the executable keys assign and internal, and the deprecated aliases
    When the model is validated
    Then no W047 warning is reported

  Scenario: Unknown keys are named by their entry
    Given a sub-state "outer" with "bogus: 1", a nested sub-state "inner" with "wibble: 2" and a top-level transition with "priority: 3"
    When the model is validated
    Then W047 names "bogus" in "outer", "wibble" in "outer.inner" and "priority" in the transition "outer → outer (transitions[0])"

  Scenario: A misplaced trigger key says where it belongs
    Given a transition that declares "after: 5 s" beside its target
    When the model is validated
    Then a W047 warning says "after" belongs inside the transition's accept: map

  Scenario: Other element types are not checked
    Given a PartDef that carries a transitions: list with an unknown key
    When the model is validated
    Then no W047 warning is reported for that entry

  Scenario: The warning gates a build
    Given the StateDef of the first scenario and a Configuration that does not select AutoClose
    When validate --config and validate --deny W047 run
    Then W047 is reported under --config and --deny W047 exits 2
```
