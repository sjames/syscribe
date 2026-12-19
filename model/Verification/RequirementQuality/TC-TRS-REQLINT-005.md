---
type: TestCase
id: TC-TRS-REQLINT-005
name: "earsPattern is checked, E132 when malformed, and --ears classifies each obligation sentence"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint.rs
verifies:
  - REQ-TRS-REQLINT-006
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: earsPattern is checked, E132 when malformed, and --ears classifies each obligation sentence

  Scenario: EARS
    Given earsPattern: event on a requirement with an event and a ubiquitous sentence
    Then the ubiquitous sentence is W118
    And a malformed earsPattern is E132
    And req-lint --ears --json classifies event, ubiquitous, state, unwanted and optional sentences and counts them
    And set earsPattern= refuses an unknown pattern
```
