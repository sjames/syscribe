---
type: TestCase
id: TC-TRS-SAMPLE-006
name: "sample bounds its work and reports newSlices"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sampling.rs
verifies:
  - REQ-TRS-SAMPLE-006
tags:
  - variability
---

```gherkin
Feature: t-wise sampling

  Scenario: t
    Then --t 4, 0 or x and an unknown option are usage errors with exit 1

  Scenario: too many tuples
    Then 500 independent features with --t 3 are refused naming 500 and 165668000

  Scenario: max-configs
    Then --max-configs 1 on model_gti/ makes one proposal and lists the remaining pairs

  Scenario: slices
    Given a feature that gates no element
    Then each proposal has newSlices 0, --no-slices omits it, nothing is written, and a gating feature gives newSlices above 0
```
