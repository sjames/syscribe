---
id: TC-TRS-REPO-005
type: TestCase
testLevel: L3
status: active
name: "Verify target-inspecting rules apply to peer targets: E104, E105, E129, E311, W303, E312, E313, E315, E316 on the local file; no false E311/E314/E316"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-005.sh
verifies:
  - REQ-TRS-REPO-005
---

```gherkin
Feature: Typed checks on peer targets

  Scenario: wrong peer targets raise the local codes
    Given the bad hub
    When the tool validates it
    Then E104 and E129 are reported on TC-BAD-001
    And E105 and E311 are reported on REQ-BAD-001
    And W303 is reported on REQ-BAD-002
    And E312, E313 and E315 are reported on HomeHub
    And E316 is reported on Monitor

  Scenario: valid peer targets raise no false error
    Given the clean hub naming a peer ADR, refining a peer requirement and allocating a deployment package to a peer hardware part
    When the tool validates it
    Then none of E311, E312, E313, E314, E315 or E316 is reported
```
