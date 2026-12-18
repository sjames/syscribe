---
type: Requirement
id: REQ-TRS-LSP-046
name: "Folding ranges for the frontmatter and fenced blocks"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - editor
---

The server shall answer `textDocument/foldingRange` with a range for the YAML frontmatter (from the
opening to the closing `---`) and one for each fenced code block of the body (from the opening to
the closing fence; an unterminated fence runs to the last line), all of kind `region`. Ranges are
those of the document as the editor holds it. Nothing is written.
