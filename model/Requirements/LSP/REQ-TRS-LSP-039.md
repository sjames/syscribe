---
type: Requirement
id: REQ-TRS-LSP-039
name: "Create child requirement is a refactor on any Requirement"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCodeActionsADR
tags:
  - codeaction
  - refactor
---

On a Requirement the server shall offer the `refactor.extract` action "Create child requirement",
a new Requirement with the next free id of the parent's id area, `derivedFrom:` set to the parent
and `breakdownAdr:` chosen as for `W005`, when the client can create files.
