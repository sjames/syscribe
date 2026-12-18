---
type: Requirement
id: REQ-TRS-LSP-021
name: "The LSP field catalogue is generated from the field reference, not kept by hand"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCompletionRenameADR
tags:
  - lsp
  - completion
---

The field catalogue behind key completion, skeletons, key hover and value hints shall be derived
at run time from the sources `syscribe` already ships, so it cannot drift from them.

## Behavior

- Field names, the types they apply to, their value type, description, entry keys (`{a, b?: x|y}`
  in the row) and enumerated values are parsed from the frontmatter tables of
  `prompts/spec/fields.md` (the text of `syscribe spec fields`). A table without an "Applies to"
  column applies to the type named in its heading.
- Requiredness and enums for the core types come from the same table `help <Type>` and MCP
  `describe_type` use; status vocabularies from the validator's; skeletons from `syscribe template`;
  governing codes from the validation catalogue.
- A test fails when a field row of `fields.md` has no catalogue entry, when a row's "Applies to"
  cell names no known type or category, or when a field `help <Type>` lists is not in the
  catalogue.
