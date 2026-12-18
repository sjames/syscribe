---
type: Requirement
id: REQ-TRS-LSP-023
name: "Findings a document decides on its own are published first, within 100 ms on 10,000 elements"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - diagnostics
---

Before the whole-model pass of `REQ-TRS-LSP-022`, the server shall publish for the changed
document the findings that depend on its text alone, computed from its own elements without the
rest of the model.

## Behavior

- The document-local codes are those of frontmatter syntax and schema: `E001`, `E002`, `E004`,
  `E005`, `E006`, `E007`–`E015`, `E019`–`E023`, `E025`, `E106`, `E200`, `E201`, `W001`, `W006`,
  `W008`, `W041`, `W047`, `W048`, `W049` and `W065`. For every file, the document-local findings
  equal the findings of those codes the whole-model validation reports for it.
- The publish carries the document-local findings together with the other findings last published
  for the document, so a whole-model finding does not disappear and reappear while typing; the
  whole-model pass that follows replaces them.
- On a model of 10,000 elements, the document-local publish follows the end of the debounce within
  100 ms.
