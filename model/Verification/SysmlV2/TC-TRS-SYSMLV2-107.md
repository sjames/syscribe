---
id: TC-TRS-SYSMLV2-107
type: TestCase
testLevel: L2
status: active
name: "Verify a SysML v2 perform or action step inside an action keeps its subsetting and multiplicity."
verifies:
  - REQ-TRS-SYSMLV2-107
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps_568.rs
testFunctions:
  - a_perform_in_an_action_body_keeps_its_subsetting
  - an_unresolved_sub_action_subsetting_is_e115
  - a_sub_action_subsetting_exports_back
  - a_perform_in_an_action_body_keeps_its_multiplicity
  - a_sub_action_multiplicity_round_trips_through_export
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps_568.rs`; run with `cargo test -p syscribe-model --test sysmlv2_read_gaps_568`.

```gherkin
Feature: Sub-action subsetting (TC-TRS-SYSMLV2-107)

  Scenario: A perform inside an action body keeps its subsetting
    Given action def Mission { perform action drive :> Drive; action pic :> PictureTaking::takePicture; then perform action go : Drive; }
    When the submodel is ingested and validated
    Then the subActions of P::Mission are drive with subsets Drive, pic with subsets PictureTaking::takePicture, and go typedBy Drive
    And W938, E115 and the W007 for P::Drive are not raised

  Scenario: An unresolved sub-action subsetting is E115
    Given an ActionDef whose subActions entry a has subsets Sys::Nope
    When the model is validated
    Then E115 names sub-action 'a' subsets and Sys::Nope, and W938 is not raised

  Scenario: A sub-action subsetting exports back
    Given an ActionDef whose subActions entry drive has kind PerformAction and subsets Sys::Drive
    When the model is exported to SysML v2 and read back
    Then the export contains action drive :> Sys::Drive; and the read-back entry is the same

  Scenario: A perform inside an action body keeps its multiplicity
    Given action def Mission { perform action drive[2] :> Drive; perform action go[0..1] : Drive; action spin[*] : Drive; then perform action stop : Drive; }
    When the submodel is ingested and validated
    Then the subActions of P::Mission have the multiplicities 2, 0..1 and *, and stop has none
    And W938 is not raised

  Scenario: A sub-action multiplicity round-trips through export
    Given the action def Mission above
    When it is exported to SysML v2 and read back
    Then the export contains [2], [0..1] and [*], drops nothing, and the read-back subActions are the same
```
