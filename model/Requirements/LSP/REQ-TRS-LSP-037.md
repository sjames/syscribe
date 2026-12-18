---
type: Requirement
id: REQ-TRS-LSP-037
name: "A malformed id gets the nearest valid id, with its references and file name"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

For an id-pattern finding (`E006`, `E200`, `E300` and the other id patterns) the server shall
offer "Change id to <id>", the nearest valid id of the type.

## Behavior

- Upper case, `-` separators, a prefix the type accepts (`[ids.prefixes]` included) and a number
  of at least three digits; when that id is taken, the next free number of the same prefix.
- Every reference to the old id is rewritten, and the file is renamed when its name was the id and
  the client can rename files.
