---
type: TestCase
id: TC-TRS-LSP-021
name: "Every field of the field reference has a catalogue entry"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/src/lsp/fields.rs
verifies:
  - REQ-TRS-LSP-021
tags:
  - lsp
  - completion
---

```gherkin
Feature: The field catalogue follows the field reference

  Scenario: every field row is catalogued
    Given the frontmatter tables of prompts/spec/fields.md
    Then every backticked field name in a row's first cell has a catalogue entry

  Scenario: every Applies-to cell is understood
    Given the catalogue rows
    Then no row's applicability is unparsed

  Scenario: every field help lists is catalogued
    Given the fields `help <Type>` lists for every known type
    Then each one has a catalogue entry
```
