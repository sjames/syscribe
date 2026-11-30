---
id: TC-TRS-VIEWTAB-006
type: TestCase
testLevel: L3
status: active
name: "Verify LaTeX width columns are ragged-right and long mark notes wrap"
verifies:
  - REQ-TRS-VIEWTAB-006
sourceFile: repo:crates/syscribe/tests/view_table.rs
testFunctions:
  - latex_width_columns_are_ragged_and_a_long_note_wraps
  - latex_is_a_longtable_with_caption_label_and_escaping
---

```gherkin
Feature: Verify LaTeX width columns are ragged-right and long mark notes wrap (TC-TRS-VIEWTAB-006)

  Scenario: Ragged columns and wrapping notes
    Given a view with width columns and a long mark note
    When it is rendered with --format latex
    Then the width columns are ragged and the note sits in a wrapping column
```
