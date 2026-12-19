---
type: TestCase
id: TC-TRS-REQLINT-003
name: "Terms per file and on a Glossary sheet quieten their words; avoid words are W117; malformed Terms are errors"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint.rs
verifies:
  - REQ-TRS-REQLINT-004
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: Terms per file and on a Glossary sheet quieten their words; avoid words are W117; malformed Terms are errors

  Scenario: the glossary
    Given a per-file Term and a Glossary sheet
    Then the sheet's entries are Terms with derived ids under the sheet, carrying its tags
    And a word of a Term is not W110 or W116, an avoid word is W117 naming the preferred term, and a deprecated Term with a successor is W117

  Scenario: malformed and duplicate
    Given a Term with no definition, a two-word acronym and an unknown status, a synonym shared with another Term, a nameless and an id-colliding sheet entry, and terms: on a PartDef
    Then validate raises E130, E131 and W048
```
