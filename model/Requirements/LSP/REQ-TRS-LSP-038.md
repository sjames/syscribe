---
type: Requirement
id: REQ-TRS-LSP-038
name: "A status outside the vocabulary gets the nearest valid status"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

For a status outside the type's vocabulary (`E007`, `E304` and the like) the server shall offer
"Set status to `<v>` (was `<x>`)" for the nearest values of the type's vocabulary, the nearest
first, or for every value when none is near.
