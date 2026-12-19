---
type: TestCase
id: TC-TRS-KNOCKOUT-005
name: "The knockout command grades, brackets, scores and gates"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-006
tags:
  - verification
  - value-references
---

```gherkin
Feature: The knockout command grades, brackets, scores and gates

  Scenario: report
    Given a screen of the fixture
    Then survivors come first, each subject has one grade, its detectors and its bracket

  Scenario: json
    Given --json
    Then the document has lens, subjects, baselineFailing and score

  Scenario: slack
    Given --slack
    Then the bracket narrows to the flip value

  Scenario: score and gate
    Given --min-score above the score, and knockout_ring near
    Then the command exits 2, and loose stops counting

  Scenario: usage
    Given an ambiguous or unknown subject
    Then the command exits 1 listing the candidates
```
