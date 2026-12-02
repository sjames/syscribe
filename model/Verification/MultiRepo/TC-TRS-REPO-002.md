---
id: TC-TRS-REPO-002
type: TestCase
testLevel: L3
status: active
name: "Verify connection endpoints are walked across a repoImports mount: W056 for a missing peer port, E127 (not E512) for a missing local part, inherited peer ports accepted"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-002.sh
verifies:
  - REQ-TRS-REPO-002
---

```gherkin
Feature: Feature chains across a mount (GH #540)

  Scenario: a missing port on a peer-typed part is W056
    Given HomeHub connecting to sensing.nosuchport, sensing typed by the peer SensorUnit
    When the tool validates the bad hub
    Then W056 names nosuchport

  Scenario: a missing local part is E127, never E512
    Given HomeHub connecting to nosuchpart.command
    When the tool validates the bad hub
    Then E127 names nosuchpart
    And no E512 is reported

  Scenario: ports owned or inherited by the peer type are accepted
    Given HomeHub connecting to sensing.command and the inherited sensing.status
    When the tool validates the clean hub
    Then neither W056 nor E127 is reported
```
