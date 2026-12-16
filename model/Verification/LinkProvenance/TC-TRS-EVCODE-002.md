---
type: TestCase
id: TC-TRS-EVCODE-002
name: "linkProvenance is parsed, checked and kept out of the suspect projection"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/link_provenance.rs
testFunctions:
  - a_well_formed_entry_raises_nothing_and_a_malformed_one_is_e332
  - an_entry_for_a_target_that_is_not_linked_is_w330
  - recording_provenance_does_not_make_links_to_the_element_suspect
tags:
  - traceability
verifies:
  - REQ-TRS-EVCODE-002
---

```gherkin
Feature: linkProvenance is parsed, checked and kept out of the suspect projection

  Scenario: A malformed entry is E332
    Given an element with a linkProvenance entry
    When the entry has an unknown method, no method, an unknown key, or an unknown verdict
    Then E332 names the target and the fault, and a well-formed entry raises nothing

  Scenario: An entry for a target that is not linked is W330
    Given an entry keyed by a requirement the element does not satisfy
    When the model is validated
    Then W330 is raised

  Scenario: Recording provenance makes no link suspect
    Given a baselined link to an element
    When provenance is recorded on that element
    Then no W090 is raised
```
