---
id: TC-TRS-REPO-004
type: TestCase
testLevel: L3
status: active
name: "Verify read queries resolve peer elements: check-ref, show, links, find, list --repos, who-verifies, trace, impact"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-004.sh
verifies:
  - REQ-TRS-REPO-004
---

```gherkin
Feature: Queries see peer elements

  Scenario: check-ref resolves a peer stable id and a mount path
    When check-ref REQ-SEN-001 and check-ref Sensing::SensorUnit run on the clean hub
    Then neither reports unresolved
    And both name the repo sensing

  Scenario: show prints a peer element
    When show REQ-SEN-001 runs
    Then it prints the name "Sense temperature" and the repo sensing

  Scenario: links shows the type of a peer target
    When links Products::HomeHub runs
    Then Sensing::SensorUnit is listed as a PartDef, not (unresolved)

  Scenario: find includes peer elements; list only with --repos
    When find SensorUnit runs
    Then the peer SensorUnit is listed
    When list PartDef runs
    Then the peer Board is not listed
    When list PartDef --repos runs
    Then the peer Board is listed

  Scenario: who-verifies, trace and impact accept a peer root
    When who-verifies, trace and impact run on REQ-SEN-001
    Then each succeeds and names the local TC-HUB-001
```
