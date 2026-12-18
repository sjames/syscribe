---
type: Requirement
id: REQ-TRS-LSP-034
name: "W005 gets a parent requirement with its breakdown ADR"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

For `W005` the server shall offer "Set derivedFrom: <parent>" for up to three candidate parent
Requirements, setting `breakdownAdr:` in the same edit.

## Behavior

- Candidates rank by same directory, shared id segments, already being a parent and same
  `reqDomain`; descendants and Requirements already satisfied by architecture are left out.
- The ADR is the one the parent's other children name, else the model's only accepted ADR, else a
  new proposed ADR when the client can create files; otherwise the action is not offered.
