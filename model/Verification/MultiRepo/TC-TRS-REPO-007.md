---
id: TC-TRS-REPO-007
type: TestCase
testLevel: L3
status: active
name: "Verify item references to a peer requirement: check-ref resolves an existing anchor and refuses a missing one; a local citation of a missing peer item is W092"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-007.sh
verifies:
  - REQ-TRS-REPO-007
---

```gherkin
Feature: Item references across a repo boundary (GH #546)

  Scenario: check-ref resolves a peer item anchor
    When check-ref REQ-SEN-001#report-temp runs on the clean hub
    Then it resolves, naming the repo sensing

  Scenario: check-ref refuses a missing peer item
    When check-ref REQ-SEN-001#no-such-item runs on the clean hub
    Then it exits 1 and lists the anchor report-temp

  Scenario: a local citation of a missing peer item is W092
    Given REQ-BAD-002 citing REQ-SEN-001#no-such-item
    When the tool validates the bad hub
    Then W092 is reported on REQ-BAD-002 naming no-such-item

  Scenario: a resolving peer citation is silent
    Given TC-HUB-001 citing REQ-SEN-001#report-temp
    When the tool validates the clean hub
    Then no W092 is reported
```
