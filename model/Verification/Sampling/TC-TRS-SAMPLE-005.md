---
type: TestCase
id: TC-TRS-SAMPLE-005
name: "sample --base samples what a Configuration leaves open"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sampling.rs
verifies:
  - REQ-TRS-SAMPLE-005
tags:
  - variability
  - binding-time
---

```gherkin
Feature: t-wise sampling

  Scenario: staged base
    When sample --base CONF-PLF-BUILD-001 runs on examples/ple-fixture
    Then the universe holds only open features, no proposal names a decided one, the written children derive from the base with no error, and a rerun proposes nothing

  Scenario: base status
    Then a draft or unknown base exits 1

  Scenario: cross-tier constraints
    Then on the hple vehicle tier sample without --base exits 1 naming the constraint, and with --base it succeeds

  Scenario: lower-tier facts
    Given a vehicle feature that excludes the consolidated pack's active cooling
    Then every proposal deselects it, carries the base's subConfigurations, and validates
```
