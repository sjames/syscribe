---
type: TestCase
id: TC-TRS-USAGE-006
name: "The value checks run per Configuration and on every origin, and are documented"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/usage_conformance_cli.rs
verifies:
  - REQ-TRS-USAGE-001
tags:
  - format
  - variability
---

```gherkin
Feature: Usage conformance across variants and origins

  Scenario: gated alternatives that disagree on the inherited type
    Given a definition whose feature v is typed Byte for EU and Small for US, and a usage that binds v to 50
    When validate runs
    Then the base model raises no E682, validate --config CONF-US raises it and CONF-EU does not

  Scenario: a bound enumeration value
    Given an enumeration-typed entry bound to a feature parameter that CONF-US binds to BOGUS
    Then the base model and CONF-EU raise no E684, and CONF-US raises E684 naming BOGUS

  Scenario: annotated source
    Given an annotated C file whose marker declares out-of-range, non-literal and over-count values
    Then E682, E684 and E686 are raised against the C file

  Scenario: documentation
    Then explain E684, E685, E686 and W684 describe the codes, explain E682 covers redefinition, help Part names the codes and the spec defines the effective type
```
