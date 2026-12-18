---
type: Requirement
id: REQ-TRS-LSP-018
name: "Completion in an empty or type-only file offers a whole-element skeleton with the next free id"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCompletionRenameADR
tags:
  - lsp
  - completion
---

In a document that is empty, or whose only frontmatter key is `type:`, the server shall offer a
completion item "<Type> (skeleton)" that replaces the document with the type's skeleton from
`syscribe template <Type>`.

## Behavior

- An empty document is offered one skeleton per type that has a template; a type-only document
  is offered the skeleton of its type only.
- For an id-identified type, the skeleton's placeholder id is replaced by an unused id: the file
  name when it is a valid, unused id of the type; otherwise the next free id (`next-id` logic,
  live reservations skipped) for the id prefix most used by elements of that type in the same
  directory, or the type's built-in prefix when there is none. Computing it never writes the
  reservation store.
- For a name-identified type, the skeleton's `name:` is the file stem.
- The item is a snippet: every other placeholder reference left uncommented in the template's
  frontmatter (a `-PREFIX-` id, such as a `TestCase`'s `verifies:` target) is a tab stop for the
  author to fill. The inserted `Requirement`, `ADR` and `PartDef` skeletons validate with no error
  as inserted; a `TestCase` skeleton does once its `verifies:` tab stop names a requirement (a test
  case must verify something, `E013`).
- The edit is a `textEdit` on the cursor line plus `additionalTextEdits` deleting the rest of the
  document (LSP requires the main edit to be single-line).
