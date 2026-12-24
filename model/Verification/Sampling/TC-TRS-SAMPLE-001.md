---
type: TestCase
id: TC-TRS-SAMPLE-001
name: "sample reports the t-wise coverage of the authored Configurations"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sampling.rs
verifies:
  - REQ-TRS-SAMPLE-001
tags:
  - variability
---

```gherkin
Feature: t-wise sampling

  Scenario: the repository models
    When sample --t 2 runs on model_gti/ and model/
    Then it reports 299 valid pairs over 13 features with 238 covered, and 132 valid with 96 covered

  Scenario: universe
    Given a catalogue with a core, a dead, an abstract and a retired feature
    Then none of them is in the universe and the candidate, valid and covered counts are 24, 23 and 6

  Scenario: read-only
    Then a run without --write leaves every file unchanged
```
