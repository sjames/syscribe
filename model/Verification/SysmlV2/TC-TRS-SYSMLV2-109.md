---
id: TC-TRS-SYSMLV2-109
type: TestCase
testLevel: L2
status: active
name: "Verify operation calls, an accept's after, call timeouts and loops with no loopKind export and read back."
verifies:
  - REQ-TRS-SYSMLV2-109
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_export_calls.rs
testFunctions:
  - every_construct_exports_with_no_degradation
  - every_construct_reads_back_to_the_same_fields
  - an_operation_call_is_a_typed_action_with_its_arguments
  - after_is_a_time_trigger_or_an_annotation_beside_a_payload
  - a_loop_with_no_loop_kind_is_a_while_loop_and_keeps_is_parallel
  - a_call_timeout_survives_the_round_trip
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_export_calls.rs`; run with `cargo test -p syscribe-model --test sysmlv2_export_calls`. The ratchet over `model_gti`'s actions is `crates/syscribe-model/tests/sysmlv2_export_ratchet.rs`.

```gherkin
Feature: Export of operation calls, after, timeouts and loops (TC-TRS-SYSMLV2-109)

  Scenario: Every construct exports with no degradation
    Given the ActionDef ReportFault (the GH #365 example widened with a payload-less after, call timeouts, a perform's to, a quantity argument, a loop with no loopKind, a parallel loop and an unconditioned loop)
    When it is exported to SysML v2
    Then the export summary counts 0 degraded behaviour entries and no line says not exported

  Scenario: Every construct reads back to the same fields
    Given the export of ReportFault
    When it is ingested as a sysmlSubmodel
    Then its subActions equal the authored ones, with loopKind while (or loop) spelled out where it was absent

  Scenario: An operation call is a typed action with its arguments
    Given a PerformAction latch with operation Sys::Supervisor::enterFault and arguments reason 7 and hold 2 s
    When it is exported and read back
    Then the export contains action latch : Sys::Supervisor::enterFault { in reason = 7; in hold = 2 [s]; and operation = 'Sys::Supervisor::enterFault' in @SyscribeStep
    And the read-back entry has operation Sys::Supervisor::enterFault, no typedBy and hold 2 s

  Scenario: After is a time trigger, or an annotation beside a payload
    Given an AcceptAction settle with after 500 ms and an AcceptAction awaitRearm with payload, via and after 2 s
    When they are exported and read back
    Then the export contains action settle accept after 500 [ms] { and 'after' = '2 s' in the awaitRearm accept's annotation
    And settle reads back with after 500 ms and no trigger

  Scenario: A loop with no loopKind is a while loop and keeps isParallel
    Given LoopActions poll (condition, no loopKind), fanOut (isParallel true) and spin (no condition, no loopKind)
    When they are exported and read back
    Then poll is loopKind while with its condition, fanOut keeps isParallel true and its condition, and spin is loopKind loop

  Scenario: A call timeout survives the round trip
    Given calls latch with timeout 50 ms and notify with timeout 1 s
    When they are exported and read back
    Then each timeout is in the step's @SyscribeStep and reads back as authored
```
