---
type: TestCase
id: TC-TRS-SEQ-005
name: "An accept with a timeout shows it as a timing constraint; a timer is a self-message"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/vis_derive_sequence.rs
verifies:
  - REQ-TRS-SEQ-005
tags:
  - diagram
  - sequence
---

```gherkin
Feature: Timeouts in derived sequence diagrams

  Scenario: an accept with after
    Then its message is labelled with {timeout <duration>}

  Scenario: a timer
    Then an accept with after and no via is a self-message on the subject labelled (after <duration>)
```
