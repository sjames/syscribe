---
type: TestCase
id: TC-TRS-OVERLAY-015
name: "End to end: import, annotate locally, re-import a changed text, review, and prune"
status: active
testLevel: L3
sourceFile: repo:crates/syscribe/tests/overlay_lifecycle.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-000
---

Runs the whole lifecycle in one git-backed temporary model, through the CLI only.

```gherkin
Feature: Imported requirements with local overlays, end to end

  Scenario: The source text stays the source's and local decisions survive re-import
    Given a model with feature FEAT-FA, configuration CONF-VA selecting it, an accepted ADR-OEM-001 and stakeholder REQ-STK-001
    When I run "import-reqif oem-v1.reqif --into Imported"
    Then validate exits 0 and every imported requirement is draft
    When I run "applies-when REQ-IMP-001 --set FEAT-FA", "set REQ-IMP-001 breakdownAdr=ADR-OEM-001", "set REQ-IMP-001 derivedFrom.add REQ-STK-001" and "set REQ-IMP-001 status=approved"
    And an active L2 TestCase verifies REQ-IMP-001 and a PartDef satisfies it
    Then "validate --config CONF-VA" exits 0 with no W002 or W300 on REQ-IMP-001
    And "trace REQ-STK-001" lists REQ-IMP-001 as a derived child
    And "set REQ-IMP-001 name=Mine" exits 1
    When I run "import-reqif oem-v2.reqif --into Imported --update" where the text of REQ-IMP-001 changed
    Then the overlay of REQ-IMP-001 is unchanged
    And "validate --deny W570" exits 2 naming the overlay of REQ-IMP-001
    And "overlay show REQ-IMP-001" shows the text change
    When I run "overlay accept REQ-IMP-001"
    Then "validate --deny W570" exits 0
    When oem-v3.reqif drops REQ-IMP-001 and I run "import-reqif oem-v3.reqif --into Imported --update --prune"
    Then validate raises E570 on the overlay of REQ-IMP-001
```
