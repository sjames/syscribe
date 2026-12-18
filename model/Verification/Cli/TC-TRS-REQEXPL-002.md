---
type: TestCase
id: TC-TRS-REQEXPL-002
name: "the Requirements Explorer creates children and tests and links elements through the guarded write"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-server/tests/req_graph_edit.rs
verifies:
  - REQ-TRS-REQEXPL-002
tags:
  - server
---

```gherkin
Feature: editing from the requirements explorer

  Scenario: edit options
    Then a requirement is offered the next free child and test ids, their packages and its children's breakdown ADR

  Scenario: create a child
    Then a dry run writes nothing, the child is written with derivedFrom and breakdownAdr, the reload is broadcast and the graph shows it

  Scenario: create a verifying test case
    Then a draft TestCase verifying the requirement is written and the requirement's verification becomes planned

  Scenario: link satisfies, verifies and derivedFrom
    Then the reference is added to the source and the existing entries are kept

  Scenario: refusals
    Then a malformed or used id, a wrong source type, an existing link, an unresolved element or ADR and a malformed package are refused with the reason and nothing is written

  Scenario: client requests
    Then the page's link request puts the reference on the source and its summary reports the refusal and the findings
```
