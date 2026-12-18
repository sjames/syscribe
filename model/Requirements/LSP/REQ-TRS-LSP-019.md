---
type: Requirement
id: REQ-TRS-LSP-019
name: "Hover on a frontmatter key documents the field"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - hover
---

When the cursor is on a frontmatter key, `textDocument/hover` shall return the field's
documentation from the field catalogue (`REQ-TRS-LSP-021`).

## Behavior

- The hover names the field and its type, says whether it is required for the element's type,
  and gives the description, the allowed values (with their meanings, `REQ-TRS-LSP-020`) and the
  keys of an entry when the field is structured.
- It lists the validation codes that govern the field: the codes whose row in the validation
  catalogue (`syscribe spec validation`) names the field, errors first, e.g. `E310` for
  `breakdownAdr`.
- A key of a nested entry (e.g. `kind` inside a `quantities:` entry) is documented as that entry
  key, with its allowed values.
- Hover on a key the catalogue does not know returns nothing from this rule; the existing element
  hover (`REQ-TRS-LSP-005`) and the product-line hovers (`REQ-TRS-LSPHOVER-001`) are unchanged.
