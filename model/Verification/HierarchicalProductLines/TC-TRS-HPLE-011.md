---
id: TC-TRS-HPLE-011
type: TestCase
testLevel: L2
status: active
name: "Verify a lower tier's exports: lets an upper tier name only exported features and parameters (E524 listing the exports), that everything is visible without exports:, that a malformed, unresolved or out-of-subtree entry is E525 in the lower tier, and that exports: on a FeatureDef is W048."
sourceFile: repo:crates/syscribe/tests/hple_two_level.rs
testFunctions:
  - exports_allow_what_is_exported
  - exports_deny_an_unexported_feature_and_list_the_exports
  - exports_deny_an_unexported_parameter_binding
  - exports_absent_means_everything_is_visible
  - exports_malformed_unresolved_or_outside_the_subtree_is_e525_in_the_lower_tier
  - exports_on_a_feature_def_is_w048
verifies:
  - REQ-TRS-HPLE-009
tags:
  - variability
  - multi-repo
---

Drives the real binary on a two-repository vehicle/battery product line written to a temporary
directory (`ADR-SYS-HPLE-002` decision 6). Run with
`cargo test -p syscribe --test hple_two_level exports`.

```gherkin
Feature: Lower-tier interface exports: (TC-TRS-HPLE-011)

  Scenario: An exported feature and parameter may be named
    Given the battery Features package exports FEAT-PACK-LFP, Features::Pack.capacityKwh and Features::Pack.cellCount
    And the vehicle's Long requires FEAT-PACK-LFP and its Configuration binds both parameters
    When both models are validated
    Then no E524 and no E525 is reported

  Scenario: An unexported feature is E524 listing the exports
    Given Long requires FEAT-PACK-NMC
    When the vehicle model is validated
    Then one E524 lists FEAT-PACK-LFP and Features::Pack.capacityKwh

  Scenario: An unexported parameter binding is E524
    Given the battery exports do not list Features::Pack.cellCount
    When the vehicle model binding it is validated
    Then one E524 names cellCount

  Scenario: Without exports: everything is visible
    Given the battery model declares no exports:
    Then requiring FEAT-PACK-NMC reports no E524

  Scenario: A bad exports: entry is E525 in the lower tier
    Given exports: entries naming nothing, a Configuration, and an undeclared parameter
    Then the battery model reports three E525
    And an entry naming a FeatureDef outside the declaring package is one E525
    And an exports: that is not a list is one E525

  Scenario: exports: on a FeatureDef is W048
    Given a FeatureDef declaring exports:
    Then one W048 and no W047 is reported
```
