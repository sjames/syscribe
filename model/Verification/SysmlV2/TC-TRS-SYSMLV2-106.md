---
id: TC-TRS-SYSMLV2-106
type: TestCase
testLevel: L2
status: active
name: "Verify directed SysML v2 item and part usages inside an action are its parameters."
verifies:
  - REQ-TRS-SYSMLV2-106
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps_568.rs
testFunctions:
  - directed_item_and_part_usages_in_an_action_def_are_its_parameters
  - directed_item_and_part_usages_in_a_sub_action_are_its_parameters
  - directed_item_and_part_parameters_round_trip_through_export
  - attribute_parameters_carry_no_kind
  - a_native_item_parameter_exports_with_its_kind
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps_568.rs`; run with `cargo test -p syscribe-model --test sysmlv2_read_gaps_568`.

```gherkin
Feature: Directed item and part usages as action parameters (TC-TRS-SYSMLV2-106)

  Background:
    Given action def Fill { in item fuel : Fuel; out part tanks : Tank[2]; inout item spare : Fuel; item note : Fuel; action pump { in item x : Fuel; out part t : Tank; } }
    And action refill { in item fuel : Fuel; }

  Scenario: Directed usages of an action def and an action are its parameters
    When the submodel is ingested
    Then P::Fill has the parameters fuel (Item, in, Fuel), tanks (Part, out, Tank, multiplicity 2) and spare (Item, inout, Fuel)
    And fuel, tanks and spare are not child elements of P::Fill
    And the undirected note stays the Item P::Fill::note
    And P::refill has the parameter fuel (Item, in, Fuel)

  Scenario: Directed usages of a sub-action are its parameters
    When the submodel is ingested
    Then the subActions entry pump of P::Fill has the parameters x (Item, in, Fuel) and t (Part, out, Tank)

  Scenario: Directed item and part parameters round-trip through export
    When the submodel is ingested, exported to SysML v2 and read back
    Then the export contains in item fuel, out part tanks, inout item spare, in item x and out part t, and drops nothing
    And the read-back parameters of P::Fill and P::refill and the subActions of P::Fill are the same

  Scenario: Attribute parameters carry no kind
    Given action def Go { in attribute a : Cmd; out b : Cmd; action s { in attribute c : Cmd; } }
    When the submodel is ingested
    Then the parameters a, b and c have no type key

  Scenario: A native item parameter exports with its kind
    Given an ActionDef with parameters fuel (type Item, in, Sys::Fuel) and tanks (type Part, out, Sys::Tank, multiplicity 2) and a sub-action pump with the parameter x (type Item, in, Sys::Fuel)
    When the model is exported to SysML v2 and read back
    Then the export contains in item fuel : Sys::Fuel;, out part tanks : Sys::Tank [2]; and in item x : Sys::Fuel;
    And the read-back parameters and subActions are the same
```
