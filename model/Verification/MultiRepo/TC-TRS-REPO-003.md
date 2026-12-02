---
id: TC-TRS-REPO-003
type: TestCase
testLevel: L3
status: active
name: "Verify n2 and connectivity include peer elements reached across a mount, tagged with their repo"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-003.sh
verifies:
  - REQ-TRS-REPO-003
---

```gherkin
Feature: Interface analysis across a mount (GH #540)

  Scenario: n2 lists a peer-typed part
    Given HomeHub with part sensing typed by the mounted peer SensorUnit
    When n2 Products::HomeHub runs
    Then the axis lists SensorUnit tagged repo sensing
    And the output is not "(no parts in scope)"

  Scenario: n2 JSON carries the repo
    When n2 Products::HomeHub --format json runs
    Then the peer axis entry carries "repo": "sensing"

  Scenario: connectivity reaches the peer element
    When connectivity Products::HomeHub runs
    Then a featureTyped edge reaches SensorUnit
```
