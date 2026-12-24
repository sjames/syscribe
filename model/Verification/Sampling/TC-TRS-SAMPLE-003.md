---
type: TestCase
id: TC-TRS-SAMPLE-003
name: "sample --write writes draft Configurations through the guarded write"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sampling.rs
verifies:
  - REQ-TRS-SAMPLE-003
tags:
  - variability
---

```gherkin
Feature: t-wise sampling

  Scenario: model_gti
    When sample --write Configurations/Sampled runs on a copy of model_gti/
    Then at most 5 draft files tagged sampled are written with the command, seed and version in the body
    And validate exits 0, each file's effective selection is the proposal's, and a rerun reports 299 of 299

  Scenario: outside the model
    Then --write to a directory outside the model root exits 1 and writes nothing

  Scenario: evidence notice
    Given [results] transfer is on
    Then one notice says that global evidence is judged over more products
```
