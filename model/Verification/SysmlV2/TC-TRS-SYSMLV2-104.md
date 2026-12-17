---
id: TC-TRS-SYSMLV2-104
type: TestCase
testLevel: L2
status: active
name: "Verify a SysML v2 perform action keeps its subsetting, typing and multiplicity."
verifies:
  - REQ-TRS-SYSMLV2-104
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps.rs
testFunctions:
  - perform_action_keeps_its_subsetting_typing_and_multiplicity
  - perform_action_with_subsetting_exports_back
  - an_action_performed_by_subsetting_counts_as_used
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps.rs`; run with `cargo test -p syscribe-model --test sysmlv2_read_gaps`.

```gherkin
Feature: SysML v2 perform action (TC-TRS-SYSMLV2-104)

  Scenario: A perform action keeps its subsetting, typing and multiplicity
    Given part def Car { perform action drive :> Drive; perform action takePicture[*] :> PictureTaking::takePicture; perform action go : Drive [2]; }
    When the submodel is ingested
    Then P::Car has performs drive with subsets Drive, takePicture with multiplicity * and subsets PictureTaking::takePicture, and go with typedBy Drive and multiplicity 2

  Scenario: An action performed by subsetting counts as used
    Given part def Car { perform action drive :> Drive; }
    When the model is validated
    Then W007 is not raised for P::Drive

  Scenario: A perform action named by subsetting exports back
    Given a PartDef whose performs entry is name drive with subsets Drive
    When the model is exported to SysML v2
    Then the export contains perform action drive :> Drive;
```
