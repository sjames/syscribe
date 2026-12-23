---
id: TC-TRS-HPLE-009
type: TestCase
testLevel: L2
status: active
name: "Verify contributesTo: and a Configuration's satisfies: are W047 naming their replacement and create no link, that a Part's satisfies: is unaffected, that E210/E211/E214/W013 are explained as retired, and that featureModel: is still required."
sourceFile: repo:crates/syscribe/tests/hple_two_level.rs
testFunctions:
  - retired_contributes_to_is_w047_naming_requires
  - retired_configuration_satisfies_is_w047_naming_sub_configurations_and_no_link
  - retired_part_satisfies_is_not_w047
  - retired_codes_are_explained_as_retired
  - retired_configuration_still_needs_feature_model
verifies:
  - REQ-TRS-HPLE-007
tags:
  - variability
  - schema
---

Drives the real binary on small models written to a temporary directory (`ADR-SYS-HPLE-002`
decisions 1 and 8). Run with `cargo test -p syscribe --test hple_two_level retired`.

```gherkin
Feature: Retired two-level fields (TC-TRS-HPLE-009)

  Scenario: contributesTo: is W047 naming requires:
    Given a FeatureDef with contributesTo:
    When the model is validated
    Then one W047 names contributesTo and the replacement requires:

  Scenario: satisfies: on a Configuration is W047 naming subConfigurations: and creates no link
    Given a Configuration with satisfies:
    When the model is validated
    Then one W047 names satisfies and the replacement subConfigurations:
    And links on the Configuration lists no satisfies relationship

  Scenario: satisfies: on a PartDef is unaffected
    Given a PartDef that satisfies a Requirement
    When the model is validated
    Then no W047 is reported

  Scenario: The retired codes are explained as retired
    When explain runs on E210, E211, E214 and W013
    Then each answer says the code is retired

  Scenario: featureModel: is still required
    Given a Configuration without featureModel:
    When the model is validated
    Then E201 names featureModel
