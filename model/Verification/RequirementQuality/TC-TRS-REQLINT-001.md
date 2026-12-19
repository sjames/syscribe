---
type: TestCase
id: TC-TRS-REQLINT-001
name: "The default rules report the word, its line and column, in obligation sentences only"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint.rs
verifies:
  - REQ-TRS-REQLINT-002
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: The default rules report the word, its line and column, in obligation sentences only

  Scenario: vague, escape, weak modal, unitless bound and placeholder
    Given a requirement "The display shall show a clear status if possible. The unit must stop within 30. The limit is TBD."
    When req-lint runs
    Then W110 'clear', W111 'if possible', W113 'must', W115 'within 30' and W112 'TBD' are reported with their 1-based line and column
    And a sentence-initial Should and a bound with a unit are not reported
    And two runs print the same output

  Scenario: masked text is not read
    Given code, a quoted word, a link target, an anchor and 'clear' used as a verb
    Then nothing is reported

  Scenario: items
    Given "The tool shall:" followed by a numbered list
    Then a finding in an item is an obligation and names the item by anchor or number
```
