---
type: Requirement
id: REQ-TRS-LSP-017
name: "Completion at a frontmatter key position offers the fields of the element's type"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCompletionRenameADR
tags:
  - lsp
  - completion
---

When the cursor is at a key position in an element's frontmatter (a line with no `:` yet, at
column 0 or as a key of a nested mapping), the server shall offer the frontmatter fields valid
for the element's `type:`, taken from the field catalogue of `REQ-TRS-LSP-021`.

## Behavior

- At column 0, the candidates are the top-level fields whose catalogue row applies to the
  element's type. A field the frontmatter already sets is not offered again.
- Required fields of the type are sorted first.
- Each item carries `detail` (the field's type, and `required` when it is) and `documentation`
  (the field's description and allowed values).
- `insertText` is a snippet: `key: ${1|a,b|}` for a field with enumerated values, a list scaffold
  (`key:` and an indented `- ` item) for a list field, a mapping scaffold for a structured field
  whose keys the catalogue knows, and `key: ` otherwise.
- Inside an entry of a list or mapping field whose entry keys the catalogue knows (a `quantities:`
  entry, a `transitions:` entry, a `parameters:` entry, a `features:` entry of a non-`Configuration`
  element), the candidates are those entry keys instead.
- The position is read from the editor's buffer (the text of the last `didOpen`/`didChange`), so
  a key typed but not yet saved is completed; the model itself still reloads only on save
  (`REQ-TRS-LSP-007`).
- A key completion on a model of 10,000 elements answers in under 50 ms.
