---
type: TestCase
id: TC-TRS-USAGE-014
name: "Gated usages count toward the lower bound in the base model, toward the upper bound only per product; W686 is gateable and documented"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/usage_multiplicity_cli.rs
verifies:
  - REQ-TRS-USAGE-014
  - REQ-TRS-USAGE-013
tags:
  - format
  - variability
---

```gherkin
Feature: Usage counts and variability

  Scenario: lower bound
    Given a complete pump whose only filter is gated by Features::Extra
    Then the base model raises no W685, --config CONF-EU (without Extra) lists 'filter' of 'Defs::Pump' (1..2: 0 usages), and --config CONF-USX (with Extra) is quiet

  Scenario: upper bound
    Given a pump with two filters and a third gated by Features::Extra, each of multiplicity 1
    Then the base model and CONF-EU raise no W686, CONF-USX raises W686 naming the gated filter, and --all-configs reports it

  Scenario: gate
    Then validate does not trip a gate on W686 alone, and validate --deny W686 exits 2

  Scenario: documentation
    Then explain W686 names multiplicity, subsets and --deny W686, explain W685 names references and subsets: [, help Part and help PartDef name W686, and the spec, the validation catalogue, rules.md, the definitions guide and the authoring prompt document W686
```
