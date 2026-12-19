---
type: TestCase
id: TC-TRS-REQLINT-006
name: "validate lints only when enabled, only past draft, as warnings; imported requirements only with imported = true"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint.rs
verifies:
  - REQ-TRS-REQLINT-007
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: validate lints only when enabled, only past draft, as warnings; imported requirements only with imported = true

  Scenario: opt-in and past draft
    Given a review and a draft requirement with a vague term
    Then validate reports nothing without [reqLint] validate = true, and only the review one with it, naming the line and sentence
    And validate exits 0, and 2 with --deny W110, while req-lint reports both

  Scenario: imported
    Given an imported requirement in review through an overlay
    Then validate lints it only with imported = true, and req-lint always
```
