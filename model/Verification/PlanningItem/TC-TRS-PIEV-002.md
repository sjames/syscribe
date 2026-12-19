---
type: TestCase
id: TC-TRS-PIEV-002
name: "A waived evidence entry is called waived where it is added and where done is judged"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/set_evidence_waiver.rs
verifies:
  - REQ-TRS-PLANITEM-010
tags:
  - planning
  - cli
---

Integration tests in `crates/syscribe/tests/set_evidence_waiver.rs`.

```gherkin
Feature: Waived evidence is called waived

  Scenario: evidence.add with a rationale
    Given a leaf PlanningItem
    When set evidence.add ref=<requirement> rationale=<text> is run
    Then it exits 0 and says the entry is waived and does not count as proof of done
    When set evidence.add path=<file> is run without rationale=
    Then nothing is said about waivers

  Scenario: done with only waived evidence
    Given [agents] require_before_done = ["evidence"] and an item whose only evidence is waived
    When an agent runs set status=done
    Then it is refused, the refusal says the only evidence is waived and names the entry
    And it does not say the item has no evidence
    When a person sets status done and validate runs
    Then the E719 message says the evidence is waived and names the entry
```
