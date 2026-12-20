---
type: TestCase
id: TC-TRS-VARVAL-008
name: "A parameter binding drifts only the hashes of the product it changes"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/variant_hashes.rs
verifies:
  - REQ-TRS-VARVAL-008
tags:
  - variability
---

```gherkin
Feature: Hashes of gated and bound entries

  Scenario: a binding change
    Given baselines of the whole model and of each product's architecture package, and a baselined trace link to the owner
    When one Configuration binds the parameter differently
    Then only that product's baseline lists the owner as changed, the full-model baseline does not, and validate raises no W090

  Scenario: editing one alternative
    When the US alternative's value is edited
    Then the full-model baseline and both US products' baselines list the owner, the EU one does not, and the trace link is W090

  Scenario: evidence-transfer slice
    Given a record ingested for one US product
    Then it is refused for a product that binds the limit differently, naming the owner, and transfers once the binding is the same
```
