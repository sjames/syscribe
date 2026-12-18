---
type: Requirement
id: REQ-TRS-LSP-036
name: "An unresolved reference gets did-you-mean and create-element fixes"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

For an unresolved reference (`E102`, `E103`, `E110`–`E114`, `E311`, `E502`, `E503`, `E714`,
`E720`) the server shall offer "Did you mean '<X>'?" for up to three of the CLI's nearest matches of
the expected type, and "Create <Type> '<name>'" for the name as written.

## Behavior

- The nearest match is that of the CLI's "did you mean" suggestions (`suggest::nearest`).
- The created element is the expected type's template skeleton with no example reference left.
- A reference with no single expected type (`allocatedTo:`, `blockedBy:`) is never created.
- With a configuration selected, an element not active in it is not suggested.
