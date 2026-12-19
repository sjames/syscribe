---
type: TestCase
id: TC-TRS-REQLINT-002
name: "The opt-in rules need enabling and the [reqLint] table configures the rule set"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint.rs
verifies:
  - REQ-TRS-REQLINT-003
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: The opt-in rules need enabling and the [reqLint] table configures the rule set

  Scenario: W114 and W116 are off by default
    Given two shall in one sentence and an undefined acronym
    Then neither is reported until --enable or [reqLint] enable names them, and an 'otherwise' shall is not counted

  Scenario: acronyms
    Given an acronym expanded once and unit symbols after numbers
    Then only the undefined acronym is reported

  Scenario: disable and a malformed table
    Given disable = { W115 = reason } and extra_vague_words
    Then W115 is silent and the extra word is W110
    And a bare-list disable or an unknown key is W119 and req-lint exits 1
```
