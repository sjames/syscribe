---
type: TestCase
id: TC-TRS-CODESYM-001
name: "The symbol of an implementedBy path#symbol entry exists in the file"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/code_symbols.rs
verifies:
  - REQ-TRS-CODESYM-001
tags:
  - traceability
---

```gherkin
Feature: implementedBy path#symbol names a defined symbol

  Scenario: symbol present
    Given an approved PartDef with implementedBy src/lib.rs#parse and parse defined in the file
    Then no W089 and no W023

  Scenario: symbol missing
    Given the file does not define the symbol
    Then one W089 names the entry

  Scenario: draft element
    Given the element is draft
    Then no W089

  Scenario: no matcher for the language
    Given the file's extension has no matcher
    Then no W089

  Scenario: remote entry or missing file
    Given a remote URI with a fragment, or a missing file
    Then no W089 (a missing file is W023)
```
