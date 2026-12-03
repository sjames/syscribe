---
id: TC-TRS-REPO-006
type: TestCase
testLevel: L3
status: active
name: "Verify W514 for an ambiguous trailing-segment cross-repo reference, and none for a mount path, a peer qname or the clean composition"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-006.sh
verifies:
  - REQ-TRS-REPO-006
---

```gherkin
Feature: Ambiguous cross-repo references (GH #541)

  Scenario: an ambiguous trailing-segment reference is W514
    Given the peer elements Products::Probe and SensingModule::Probe
    And a local part with supertype: Probe
    When the tool validates the bad hub
    Then one W514 names Probe and both candidates
    And no E512 is reported for it

  Scenario: unambiguous forms are silent
    Given local parts with supertype: Sensing::Probe and supertype: SensingModule::Probe
    When the tool validates the bad hub
    Then neither raises W514

  Scenario: the clean composition raises no W514
    When the tool validates the clean hub
    Then no W514 is reported
```
