---
type: TestCase
id: TC-TRS-VARVAL-007
name: "Knockout screens each alternative and probes a bound value through its parameter"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/variant_knockout.rs
verifies:
  - REQ-TRS-VARVAL-007
tags:
  - variability
  - references
---

```gherkin
Feature: Knockout of values that differ between products

  Scenario: alternatives on the base model
    When knockout screens an attribute held by a gated alternative group without --config
    Then each alternative is a subject keyed Elem.attr[when <condition>], with its own value
    And a constraint reading the attribute grades each by its own value, a key names one alternative, and the whole-model screen lists them all

  Scenario: the projected entry under a Configuration
    When knockout --config --findings screens an alternative group whose entries are typed by ranged data types
    Then the probe and the re-validated file change the product's entry, so E682 kills it
    And the in-memory probe of another projected entry is noticed by its constraint

  Scenario: a bound value
    Then it is not screened, with "bound to <Feature>.<param>", on the base model and under --config
    And the parameter's subject is killed by the constraint that reads the substituted value

  Scenario: a machine reading a variant-dependent value
    Given a machine that waits for the attribute and steps that state the EU value
    When knockout screens the attribute without --config
    Then the EU alternative is killed by the scenarios, the US one is loose, and the scenarios failing on the unreduced base model are listed with the reason
    And under --config the projected entry is killed
```
