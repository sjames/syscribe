---
type: TestCase
id: TC-TRS-REQLINT-010
name: "Templates, help, search, tasks, explain and the agent guide cover the lint and the glossary"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint.rs
verifies:
  - REQ-TRS-REQLINT-010
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: Templates, help, search, tasks, explain and the agent guide cover the lint and the glossary

  Scenario: discoverability
    Then template Term and template Glossary validate clean, help Term, Glossary, req-lint and glossary print pages, help --search finds glossary, vague and EARS, help tasks names req-lint, explain covers W110–W119 and E130–E132, the agent guide mentions req-lint and Term only with a [reqLint] table, and next-id accepts TERM
```
