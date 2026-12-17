---
id: TC-TRS-SYSMLV2-108
type: TestCase
testLevel: L2
status: active
name: "Verify the derived sequence diagram follows an action a part performs by subsetting."
verifies:
  - REQ-TRS-SYSMLV2-108
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps_568.rs
testFunctions:
  - a_part_performing_an_action_only_by_subsets_derives_its_messages
  - a_performed_action_usage_shows_its_definitions_messages
tags:
  - sysmlv2
  - sequence
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps_568.rs`; run with `cargo test -p syscribe-model --test sysmlv2_read_gaps_568`.

```gherkin
Feature: Sequence diagram of an action performed by subsetting (TC-TRS-SYSMLV2-108)

  Background:
    Given the ActionDef Sys::Drive with the SendAction go to Sys::Motor

  Scenario: A part performing an action only by subsets derives its messages
    Given the PartDef Sys::Car with performs name drive, subsets Drive
    When the Sequence diagram with subject Sys::Car is derived
    Then W418 is not raised and the message go is drawn

  Scenario: A performed action usage shows its definition's messages
    Given the Action Sys::driving typedBy Sys::Drive, with no subActions of its own
    And the PartDef Sys::Car with performs name drive, subsets Sys::driving
    When the Sequence diagram with subject Sys::Car is derived
    Then W418 is not raised and the message go is drawn
```
