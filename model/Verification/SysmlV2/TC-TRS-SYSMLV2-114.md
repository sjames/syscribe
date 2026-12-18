---
id: TC-TRS-SYSMLV2-114
type: TestCase
testLevel: L2
status: active
name: "Verify executable transition fields and send state actions export and read back."
verifies:
  - REQ-TRS-SYSMLV2-114
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_export_transitions.rs
testFunctions:
  - every_transition_form_exports_with_no_degradation
  - every_transition_form_reads_back_to_the_same_fields
  - accept_as_via_guard_and_a_send_effect_are_native
  - a_quantity_is_bracketed_and_the_authored_text_is_annotated
  - after_and_when_are_time_and_change_triggers_with_the_authored_text
  - an_internal_transition_is_a_self_transition_marked_internal
  - a_send_entry_or_exit_action_is_a_native_send
  - a_feature_parameter_placeholder_is_a_feature_reference_with_the_authored_text
  - plain_sysml_reads_a_named_payload_a_constructed_send_and_a_send_entry
  - plain_sysml_assign_effects_and_time_triggers_ingest_as_before
  - model_gti_state_machines_read_back_to_the_same_fields
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_export_transitions.rs`; run with `cargo test -p syscribe-model --test sysmlv2_export_transitions`. The ratchet over the whole of `model_gti` is `crates/syscribe-model/tests/sysmlv2_export_ratchet.rs`.

```gherkin
Feature: Export of executable transition fields (TC-TRS-SYSMLV2-114)

  Scenario: Every transition form exports with no degradation
    Given the StateDef Grid (model_gti's transition forms plus a when trigger, an after over a variable, assignments beside a send, an exitAction and top-level ordinary and internal transitions) and the StateDef Shut with a send entryAction
    When they are exported to SysML v2
    Then the export summary counts 0 degraded behaviour entries and no line says not exported

  Scenario: Every transition form reads back to the same fields
    Given the export of Grid and Shut
    When it is ingested as a sysmlSubmodel
    Then their subStates, transitions and entryAction equal the authored ones, a native guard in the parser's operator spelling

  Scenario: A named payload, a guard and a send effect are native
    Given a transition accepting GridSample via samples as s with a guard and the effect send Trip via out
    When it is exported
    Then the export contains accept s : GridSample via samples if s.v > 1.2 or s.v < 0.45 do send new Trip() via 'out' then Live;
    And a send with assignments is a do action body whose assignments follow the send with then

  Scenario: A quantity is bracketed and the authored text is annotated
    Given a guard and an assignment that use 230 SI::V, 0.1 SI::ohm and 0.2 SI::A
    When they are exported
    Then the SysML writes 230 [SI::V], 0.1 [SI::ohm] and 0.2 [SI::A] and the annotation keeps the authored guard and assign

  Scenario: After and when are time and change triggers with the authored text
    Given transitions accepting after 100 ms, after deadline and when island > 0
    When they are exported and read back
    Then the export contains accept after 100 [ms], accept after deadline and accept when island > 0 with the authored text in the annotation
    And they read back as after 100 ms, after deadline and when island > 0

  Scenario: An internal transition is a self-transition marked internal
    Given internal transitions of the substate Live and a top-level internal transition from Lost
    When they are exported and read back
    Then each is written to its own source with internal = 'true' in the annotation and reads back with internal true and no target

  Scenario: A send entry or exit action is a native send
    Given the entryAction send GridLost via trip and the exitAction send Rearm via trip
    When they are exported
    Then the export contains entry send new GridLost() via trip; and exit send new Rearm() via trip;

  Scenario: A feature-parameter placeholder is a feature reference with the authored text
    Given transitions whose guard uses placeholders of Features::Grid.over and Features::Grid.fMax and whose after is a placeholder of Features::Grid.clearMs with the unit ms, or of Features::Grid.delayS alone
    When they are exported and read back
    Then the export contains if s.v > Features::Grid.over and s.f < Features::Grid.fMax and accept after Features::Grid.clearMs [ms] with the authored text in the annotation, 0 entries are degraded, and the substates read back equal to the authored ones

  Scenario: Plain SysML reads a named payload, a constructed send and a send entry
    Given SysML text with accept cmd : StartCmd, do send new Trip(code = 3, t = 2 [s]) via out and entry send new Shutdown() via gridCtl
    When it is ingested
    Then the accept is payload StartCmd as cmd, the effect is send Trip via out with payload code 3 and t 2 s, and the entryAction is send Shutdown via gridCtl

  Scenario: Plain SysML assign effects and time triggers ingest as before
    Given SysML text with do assign x := 1 and accept after 5 [s] and no annotation
    When it is ingested
    Then the effect is the display name x := 1 with no assign and the accept is the payload text after 5 [s]

  Scenario: model_gti state machines read back to the same fields
    Given the whole of model_gti exported to SysML v2
    When it is ingested as a sysmlSubmodel
    Then every StateDef's subStates, transitions and entryAction equal the authored ones, the transitions that name a feature parameter included
```
