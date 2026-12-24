---
type: TestCase
id: TC-TRS-SAMPLE-002
name: "sample proposals are valid products that complete the coverage, deterministically"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sampling.rs
verifies:
  - REQ-TRS-SAMPLE-002
tags:
  - variability
---

```gherkin
Feature: t-wise sampling

  Scenario: brute force
    Given 30 random feature models of 4 to 8 features with up to two authored Configurations
    When sample runs with t from 1 to 3
    Then the valid, covered and uncovered tuples equal a brute-force count over feature-check --enumerate
    And every proposal is an enumerated product that covers at least one new tuple
    And the proposals with the authored Configurations cover every valid tuple

  Scenario: determinism
    Then two runs with the same seed give byte-identical --json output

  Scenario: fixed point
    When the proposals are written and sample runs again
    Then validate exits 0 and nothing is proposed

  Scenario: another seed
    Then on examples/ple-fixture seeds 0 and 42 each complete the coverage with at most 10 proposals
```
