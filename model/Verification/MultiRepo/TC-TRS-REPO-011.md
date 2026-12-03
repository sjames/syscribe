---
id: TC-TRS-REPO-011
type: TestCase
testLevel: L3
status: active
name: "Verify integrity-level consistency against a peer target: E843 and W808 on a satisfying part, E842 on a derived requirement; none on the clean hub"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-011.sh
verifies:
  - REQ-TRS-REPO-009
---

```gherkin
Feature: Integrity levels across a repo boundary (GH #544)

  Scenario: a satisfying part with no level is E843
    Given peer REQ-SEN-SIL-001 with silLevel 3
    And a local part NoSil satisfying it with no level
    When the tool validates the bad hub
    Then E843 is reported on NoSil

  Scenario: a lower level without breakdownAdr is W808
    Given a local part LowSil with silLevel 1 satisfying REQ-SEN-SIL-001
    When the tool validates the bad hub
    Then W808 is reported on LowSil

  Scenario: a derived requirement with no level is E842
    Given local REQ-BAD-003 derivedFrom REQ-SEN-SIL-001 with no level
    When the tool validates the bad hub
    Then E842 is reported on REQ-BAD-003

  Scenario: the clean hub raises none
    When the tool validates the clean hub
    Then none of E841, E842, E843 or W808 is reported
```
