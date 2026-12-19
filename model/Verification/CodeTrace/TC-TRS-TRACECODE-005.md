---
type: TestCase
id: TC-TRS-TRACECODE-005
name: "Code in another git repository: an outside root is refused, sibling and submodule layouts work"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/trace_code_other_repos.rs
verifies:
  - REQ-TRS-TRACECODE-005
tags:
  - multi-repo
---

```gherkin
Feature: code in another git repository

  Scenario: a root outside the repository root
    Given a model repository and a sibling code repository
    And a [traceCode] root '../code/src'
    When trace-code runs
    Then it exits 1 naming the root and mentioning repo_root
    And no file of that root is listed, and --write-baseline writes nothing

  Scenario: validate with the gate on
    Then W328 names the root and no W326 is raised for its files

  Scenario: a root through .. that stays inside
    Then its units are named by their resolved path and match implementedBy entries

  Scenario: owners outside the repository
    Then the CLI exits 1 and the MCP tool errors, both mentioning repo_root

  Scenario: sibling checkout with repo_root
    Then owners finds the design element and trace-code reports only the file nothing names

  Scenario: git submodule
    Then owners and trace-code work without repo_root

  Scenario: documentation
    Then help trace-code and help owners name the guide
```
