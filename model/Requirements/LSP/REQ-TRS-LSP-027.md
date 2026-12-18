---
type: Requirement
id: REQ-TRS-LSP-027
name: "A document whose element is inactive in the selected configuration gets an informational hint tagged Unnecessary"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - variability
---

With a configuration selected, the server shall publish, for an open document none of whose
elements is part of the projection, one informational diagnostic that says so, instead of the
document's findings.

## Behavior

- The diagnostic has severity Information, the tag `DiagnosticTag.Unnecessary` (editors grey the
  text), source `syscribe`, no code, `data: {"inactiveIn": <the setting>}` and the range of the whole
  document.
- Its message is `not active in <Configuration id>: <reason>`. The reason is the element's effective
  condition, `` `appliesWhen: <expression>` ``, with `(from package `<qname>`)` when it is inherited
  from a package; for an element the projection drops for another reason, the reason is named (a
  TestPlan whose `configurations:` name other Configurations, an Allocation with an inactive end).
- None of the document's own findings are published with it.
- A document with at least one active element gets the projected findings (`REQ-TRS-LSP-026`).
