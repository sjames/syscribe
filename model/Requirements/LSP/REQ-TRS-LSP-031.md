---
type: Requirement
id: REQ-TRS-LSP-031
name: "W001 gets a rephrasing with shall when the normative text is a single sentence"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

For `W001` the server shall offer "Rephrase with "shall"", replacing one modal, phrase or verb
form, when the normative text of the Requirement is a single sentence.

## Behavior

- `must`, `will`, `should`, `needs to` and `is required to` become `shall`; `does not` becomes
  `shall not`; `is`/`are` become `shall be`; a third-person verb after a determiner and noun
  becomes `shall <verb>`.
- For several sentences there is no edit. A client that declares `codeAction.disabledSupport`
  gets a disabled action whose reason is the guideline; another gets nothing.
