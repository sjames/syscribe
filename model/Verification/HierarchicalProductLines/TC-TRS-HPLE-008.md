---
id: TC-TRS-HPLE-008
type: TestCase
testLevel: L2
status: active
name: "Verify an upper tier's requires:, excludes: and crossTreeConstraints: may name a FeatureDef of a consolidated lower tier and are judged against the consolidated Configurations' selections (E219, E220, E212, feature-check --deep E225), and that the lower tier's own validation reports none of it."
sourceFile: repo:crates/syscribe/tests/hple_two_level.rs
testFunctions:
  - cross_tier_requires_met_when_the_consolidated_configuration_selects_the_target
  - cross_tier_requires_violated_names_the_judged_configuration_and_repo
  - cross_tier_requires_by_qualified_name_and_by_mount_path
  - cross_tier_excludes_violated_only_when_a_consolidated_configuration_selects_the_target
  - cross_tier_cross_tree_constraints_entry_gives_the_same_findings
  - cross_tier_two_consolidated_configurations_either_satisfies_requires_both_count_for_excludes
  - cross_tier_configuration_without_sub_configurations_selects_no_lower_tier_feature
  - cross_tier_target_in_no_loaded_model_stays_e212
  - cross_tier_deep_reports_e225_and_not_a_dead_feature
  - cross_tier_lower_tier_validated_alone_reports_nothing
verifies:
  - REQ-TRS-HPLE-006
tags:
  - variability
  - multi-repo
---

Drives the real binary on a two-repository vehicle/battery product line written to a temporary
directory (`ADR-SYS-HPLE-002` decision 5). Run with
`cargo test -p syscribe --test hple_two_level cross_tier`.

```gherkin
Feature: Cross-tier feature constraints (TC-TRS-HPLE-008)

  Scenario: A requires: target selected by the consolidated Configuration is met
    Given a vehicle model whose Long feature requires the battery line's LFP feature
    And CONF-VEH-LONG selects Long and consolidates CONF-PACK-LFP
    When the vehicle model is validated and feature-checked
    Then no E219 and no E212 is reported

  Scenario: A requires: target no consolidated Configuration selects is E219
    Given CONF-VEH-LONG consolidates CONF-PACK-NMC instead
    When the vehicle model is validated
    Then exactly one E219 is reported on CONF-VEH-LONG naming CONF-PACK-NMC and the repository alias battery

  Scenario: The target may be written as a peer qualified name or a repoImports mount path
    Given Long requires Features::Lfp, or the mount path Vehicle::Bat::Lfp
    When the vehicle model consolidating CONF-PACK-NMC is validated
    Then exactly one E219 is reported and no E212

  Scenario: An excludes: target is violated only when a consolidated Configuration selects it
    Given Long excludes the LFP feature
    When CONF-VEH-LONG consolidates CONF-PACK-LFP
    Then one E220 names CONF-PACK-LFP and battery
    And consolidating CONF-PACK-NMC reports nothing

  Scenario: A crossTreeConstraints: entry gives the same findings
    Given the vehicle features are one FeatureModel sheet whose crossTreeConstraints: entry makes Long require FEAT-PACK-LFP
    When CONF-VEH-LONG consolidates CONF-PACK-NMC
    Then one E219 is reported and no E233

  Scenario: Two consolidated Configurations are judged as a whole
    Given CONF-VEH-LONG consolidates both CONF-PACK-NMC and CONF-PACK-LFP
    Then a requires: of FEAT-PACK-LFP is met and an excludes: of it is one E220

  Scenario: No subConfigurations: selects no lower-tier feature
    Given CONF-VEH-LONG consolidates nothing
    Then its requires: of FEAT-PACK-LFP is E219

  Scenario: A target in no loaded model stays E212
    Given Long requires FEAT-PACK-SODIUM, which no model declares
    When the vehicle model is feature-checked
    Then E212 is reported

  Scenario: feature-check --deep reports the violation as E225 and Long is not dead
    Given one Configuration consolidates CONF-PACK-NMC and another CONF-PACK-LFP
    When feature-check --deep runs on the vehicle model
    Then one E225 is reported, on the Configuration that consolidates CONF-PACK-NMC
    And no E224 names Features::Long

  Scenario: The lower tier on its own reports nothing
    When the battery model is validated and feature-checked with --deep
    Then no E212, E219, E220, E225 or E524 is reported
```
