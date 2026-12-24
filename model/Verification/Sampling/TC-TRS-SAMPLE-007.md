---
type: TestCase
id: TC-TRS-SAMPLE-007
name: "validate reports t-wise interaction coverage when opted in"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sampling.rs
verifies:
  - REQ-TRS-SAMPLE-007
tags:
  - variability
---

```gherkin
Feature: t-wise sampling

  Scenario: gate
    Then without [variability] interaction_coverage no W255 is raised
    And with interaction_coverage = 2 one W255 names 6 of 23 and 17 uncovered, and --deny W255 fails
    And draft proposals do not satisfy it, approved ones do
    And interaction_coverage = 4 is W757
```
