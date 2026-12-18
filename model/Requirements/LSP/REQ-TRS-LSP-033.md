---
type: Requirement
id: REQ-TRS-LSP-033
name: "W300 gets satisfies added to a compatible architecture element"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

For `W300` the server shall offer "Add `satisfies: <REQ>` to <element>" for up to three
architecture elements whose `domain` is compatible with the Requirement's `reqDomain` (`E313`).

## Behavior

- Elements satisfying a sibling Requirement rank first, then an exact domain match, shared tags
  and shared name words.
- The edit is in the architecture element's file (§12.1 link direction).
