---
type: TestCase
id: TC-TRS-LSP-056
name: "The language server places findings, definitions, references and completions in the .sysml file of a submodel"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_sysml.rs
testFunctions:
  - a_finding_sits_on_the_name_it_reports
  - a_parse_error_sits_on_its_line
  - definition_goes_into_and_out_of_the_text
  - requirement_ids_complete_after_satisfy_and_verify
verifies:
  - REQ-TRS-LSP-054
tags:
  - lsp
  - sysmlv2
---

Run with `cargo test -p syscribe --test lsp_sysml`.

```gherkin
Feature: SysML text in the language server (TC-TRS-LSP-056)

  Scenario: A finding sits on the name it reports
    Given a submodel file with "satisfy 'REQ-GD-009';" naming no requirement
    When the file is opened
    Then E114 is published on the characters of REQ-GD-009
    And W104 about Design::Controller is on the line that declares Controller

  Scenario: A parse error sits on its line
    Given a member the SysML parser rejects, below line 11
    When the file is opened
    Then W541 is published on that member, not on the first line

  Scenario: Definition goes into and out of the text
    When definition is requested on REQ-GD-001 in a satisfy statement
    Then the answer is the requirement's file
    When definition is requested on the type Sensor of a part usage
    Then the answer is the declaration of Sensor in the same file
    When references are requested on the id in the requirement's file
    Then the .sysml file is listed at the declaration of the satisfying part definition

  Scenario: Requirement ids complete after satisfy and verify
    When completion is requested after "satisfy 'REQ-"
    Then REQ-GD-001 and REQ-GD-002 are offered, each replacing the quote and the typed text with the quoted id
    And after "verify " both are offered
    And after "part x : " nothing is offered
```
