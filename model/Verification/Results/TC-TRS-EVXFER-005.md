---
type: TestCase
id: TC-TRS-EVXFER-005
name: "W618 flags slice-identical records that disagree and W619 malformed settings"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-006
tags:
  - results
  - variability
---

```gherkin
Feature: W618 flags slice-identical records that disagree and W619 malformed settings

  Scenario: divergence
    Given a pass and a fail of the same key on two slice-identical Configurations
    Then W618 names both, and nothing is raised with transfer off

  Scenario: no divergence
    Given different slices or transferable false
    Then W618 is not raised

  Scenario: malformed
    Given a bad transfer mode, a bad threshold or a non-boolean transferable
    Then W619 is raised for each, transferable on another type is W047, and explain covers both codes
```
