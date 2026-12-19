---
type: TestCase
id: TC-TRS-REQLINT-009
name: "The language server shows lint findings on the word, offers shall, Define as Term and a disabled waive, and hovers terms"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint_surfaces.rs
verifies:
  - REQ-TRS-REQLINT-009
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: The language server shows lint findings on the word, offers shall, Define as Term and a disabled waive, and hovers terms

  Scenario: diagnostics
    Given a [reqLint] table
    When a draft and a review requirement are opened
    Then each finding's range is the matched word, Information on the draft and Warning on the review one, not duplicated
    And an unsaved edit is linted

  Scenario: actions and hover
    Then must offers a quick fix to shall, clear offers a new Term file beside the existing Term, a disabled waive action names lintWaiver.add, and the hover on a defined term shows its definition

  Scenario: without a table
    Then the editor shows no lint diagnostic and no lint action
```
