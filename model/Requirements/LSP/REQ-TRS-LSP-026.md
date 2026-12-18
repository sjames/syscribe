---
type: Requirement
id: REQ-TRS-LSP-026
name: "With a configuration selected, diagnostics are the findings of the projected model, unsaved buffers included"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - variability
---

With a configuration selected (`REQ-TRS-LSP-025`), the server shall publish as diagnostics the
findings of the model projected onto it, as `validate --config` reports them.

## Behavior

- The findings are those of `projection::validate_projected` (the `validate --config` lens): the
  standard validator over the active elements, the escaping references of the variant (`E226`
  structural, `W019` traceability) and the codes the lens suppresses left out.
- They are computed over the same overlay of unsaved buffers as the whole-model pass
  (`REQ-TRS-LSP-022`): an unsaved edit that gates an element on or off, or a new unsaved file whose
  reference escapes the variant, shows before it is saved, with the same debounce and dependent pass.
- The document-local pass (`REQ-TRS-LSP-023`) keeps the lens: it leaves out the codes the projection
  suppresses, and publishes nothing for a document that shows the inactive hint (`REQ-TRS-LSP-027`).
- A document whose only elements are stored Configurations other than the selected one keeps the
  findings of the whole model: a Configuration is no product's element, and an author editing
  another product's Configuration still sees its findings.
- Definition, references, rename and the custom requests are unchanged: they read the saved whole
  model.
