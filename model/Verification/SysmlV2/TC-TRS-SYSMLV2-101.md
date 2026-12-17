---
id: TC-TRS-SYSMLV2-101
type: TestCase
testLevel: L2
status: active
name: "Verify a SysML v2 usage written in the redefinition shorthand becomes an owned usage named after the feature it redefines."
verifies:
  - REQ-TRS-SYSMLV2-101
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps.rs
testFunctions:
  - symbolic_redefinition_shorthand_becomes_an_owned_usage_named_after_the_redefined_feature
  - keyword_redefinition_shorthand_is_read_instead_of_failing_to_parse
  - keyword_redefinition_in_an_item_def_body_is_read
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps.rs`; run with `cargo test -p syscribe-model --test sysmlv2_read_gaps`.

```gherkin
Feature: SysML v2 redefinition shorthand (TC-TRS-SYSMLV2-101)

  Background:
    Given package P { part def Base { attribute mass : Real; part engine : Base; } part def Car :> Base { attribute :>> mass = 1000 [kg]; part :>> engine; } part def Truck :> Base { redefines mass = 5000 [kg]; part redefines engine { attribute rpm : Real; } } }

  Scenario: The symbol form becomes an owned usage named after the redefined feature
    When the submodel is ingested
    Then P::Car::mass is an Attribute with redefines mass, value 1000 and unit kg
    And P::Car::engine is a Part with redefines engine

  Scenario: The keyword form is read instead of failing to parse
    When the submodel is ingested
    Then W541 is not raised
    And P::Truck::mass is an Attribute with redefines mass, value 5000 and unit kg
    And P::Truck::engine is a Part with redefines engine that owns P::Truck::engine::rpm
    And W543 is not raised

  Scenario: The keyword form is read in an item def body
    Given item def Crate :> Box { redefines size = 3; }
    When the submodel is ingested
    Then W541 is not raised and P::Crate::size has redefines size and value 3
```
