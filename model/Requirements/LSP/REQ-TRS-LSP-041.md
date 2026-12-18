---
type: Requirement
id: REQ-TRS-LSP-041
name: "A configuration switch reports standard work-done progress"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - variability
---

While a configuration switch recomputes diagnostics, the server shall report standard work-done
progress to a client that declares `window.workDoneProgress`: a `window/workDoneProgress/create`
request, then `$/progress` begin and end on that token. A client that does not declare it gets
neither.
