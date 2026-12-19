---
type: TestCase
id: TC-TRS-REQLINT-007
name: "req-lint targets, exit codes and JSON rows; glossary list, show, uses and candidates"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint.rs
verifies:
  - REQ-TRS-REQLINT-008
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: req-lint targets, exit codes and JSON rows; glossary list, show, uses and candidates

  Scenario: req-lint
    Then an id and a package target narrow the run, every JSON row has its fields, findings exit 0, --deny exits 2, and an unknown code or option exits 1

  Scenario: glossary
    Then show finds a term by acronym and by an avoided word, uses lists the requirements using it, and candidates counts undefined acronyms and vague words by requirement
```
