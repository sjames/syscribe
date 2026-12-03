---
id: TC-TRS-REPO-012
type: TestCase
testLevel: L3
status: active
name: "Verify the opt-in --repos coverage view: referenced peer requirements graded by local evidence, unreferenced ones absent, default output unchanged"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-012.sh
verifies:
  - REQ-TRS-REPO-010
---

```gherkin
Feature: Composed coverage of peer requirements (GH #543)

  Scenario: requirement-coverage --repos adds referenced peer requirements
    When requirement-coverage --repos runs on the clean hub
    Then REQ-SEN-001 is listed tagged repo sensing and not unverified
    And REQ-SEN-PARENT-001 is listed tagged repo sensing
    And REQ-SEN-SIL-001 is not listed

  Scenario: the JSON carries the repo
    When requirement-coverage --repos --json runs
    Then the REQ-SEN-001 entry carries "repo": "sensing"

  Scenario: coverage --repos counts the local verification
    When coverage --repos runs on the clean hub
    Then REQ-SEN-001 is not listed as unverified
    And it names the repo sensing

  Scenario: without --repos nothing changes
    When requirement-coverage and coverage run without --repos
    Then neither mentions REQ-SEN
```
