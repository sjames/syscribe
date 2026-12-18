---
type: Requirement
id: REQ-TRS-LSP-020
name: "Enumerated-value completion carries a one-line meaning for each value"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCompletionRenameADR
tags:
  - lsp
  - completion
---

When the cursor is in the value of a field with enumerated values, the server shall offer those
values, each with a one-line meaning where the field reference gives one.

## Behavior

- `status:` offers the status vocabulary of the element's type (the `help <Type>` table, else the
  validator's own vocabulary);
  `testLevel`, `reqDomain`, `verificationMethod`, `silLevel` and `asilLevel` offer their values; any
  other field whose catalogue row lists its values (`` `a` · `b` ``) offers those.
- The meaning is shown as the item's `detail` (one line) and `documentation`. Meanings come from
  the "Enumerated values" table of `prompts/spec/fields.md`, or from the parenthetical after a
  value in the field's row (`` `L1` (unit, hosted) ``).
