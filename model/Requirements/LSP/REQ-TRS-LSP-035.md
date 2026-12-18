---
type: Requirement
id: REQ-TRS-LSP-035
name: "E310 also gets a new proposed ADR"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

For `E310`, beside the existing "Set breakdownAdr" actions, the server shall offer "Create
proposed ADR <id> and set breakdownAdr", a new `ADR` file with `status: proposed` from the
`syscribe template ADR` skeleton and the next free id, placed with the model's other ADRs.
