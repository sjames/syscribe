---
type: Requirement
id: REQ-TRS-LSP-016
name: "codeAction offers no quick-fix for diagnostics outside the defined set"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCodeActionsADR
tags:
  - lsp
  - codeaction
---

`textDocument/codeAction` shall return no `CodeAction` for a requested range whose diagnostics
are exclusively codes with no defined fix — v3 deliberately does not attempt a general-purpose
quick-fix framework (`ADR-SYS-LSP-003`). The defined fixes are those of `E310`/`W090` and, since
GH #384, those of `REQ-TRS-LSP-030`..`039`. A range covering a mix still gets the defined actions;
the other codes simply contribute none.
