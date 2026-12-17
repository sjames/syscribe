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
    Then P::Fill has the parameters fuel (in, Fuel), tanks (out, Tank, multiplicity 2) and spare (inout, Fuel)
    And fuel, tanks and spare are not child elements of P::Fill
    And the undirected note stays the Item P::Fill::note
    And P::refill has the parameter fuel (in, Fuel)

  Scenario: Directed usages of a sub-action are its parameters
    When the submodel is ingested
    Then the subActions entry pump of P::Fill has the parameters x (in, Fuel) and t (out, Tank)
```
