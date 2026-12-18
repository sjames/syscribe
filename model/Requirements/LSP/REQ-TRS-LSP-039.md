---
type: Requirement
id: REQ-TRS-LSP-039
name: "Create child requirement is a refactor on any Requirement"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - refactor
---

On a Requirement the server shall offer the `refactor.extract` action "Create child requirement",
a new Requirement with the next free id of the parent's id area, `derivedFrom:` set to the parent
and `breakdownAdr:` chosen as for `W005`, whenever the client can create files.

## Behavior

- The action is exempt from the strict check of `REQ-TRS-LSP-030` (`ADR-SYS-LSP-005`). It is
  applied in memory and offered whatever it raises.
- Its title names each finding it would raise, as computed by that in-memory validation, for
  example "…; the parent will need an integration-level test (W305)". The gaps allowed on a new
  file are not named.
