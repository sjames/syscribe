---
type: TestCase
id: TC-TRS-REQLINT-011
name: "The requirement lint end to end over the worked example and the measured models"
status: active
testLevel: L4
sourceFile: repo:crates/syscribe/tests/req_lint_example.rs
verifies:
  - REQ-TRS-REQLINT-001
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: The requirement lint end to end over the worked example and the measured models

  Scenario: worked example
    Given examples/requirement-lint
    Then req-lint reports exactly the findings its README lists, the waiver with its reason, validate warns on the requirement in review only, the declared EARS patterns hold, the glossary has eight terms and candidates lists LCD, and no file changes

  Scenario: measured models
    Then past draft the default rules report nothing in model/, three requirements in model_gti and two in model_auto
```
