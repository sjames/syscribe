---
type: TestCase
id: TC-TRS-KNOCKOUT-009
name: "refs, trace, requirement-coverage and MCP show knockout grades without changing verdicts"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-010
tags:
  - verification
  - value-references
---

```gherkin
Feature: refs, trace, requirement-coverage and MCP show knockout grades without changing verdicts

  Scenario: refs
    Given a fresh record
    Then refs shows the Knockout line

  Scenario: trace and coverage
    Given a requirement citing a value
    Then trace and requirement-coverage show its grade and the verdict is unchanged

  Scenario: mcp
    Given the MCP knockout tool with a subject cap
    Then it returns the JSON, truncated with not-screened reasons
```
