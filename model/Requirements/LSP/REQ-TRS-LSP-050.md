---
type: Requirement
id: REQ-TRS-LSP-050
name: "Hovering a diagnostic's range explains its code from the embedded catalogue, with the quick fixes on offer"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - diagnostics
---

The server shall append to the answer of `textDocument/hover`, at a position inside the range of a
diagnostic it published for the document, the explanation of the diagnostic's code.

## Behavior

1. {#text} For each distinct code at the position: the code, its severity, a link to the rule
   reference (`REQ-TRS-LSP-048`), what the rule checks and, when the catalogue gives one, the usual fix.
   The text is the one `syscribe explain <code>` and MCP `explain_finding` print, read from the
   embedded rule catalogue (`prompts/spec/validation.md`); there is no second copy.
2. {#fixes} The quick fixes the server offers for that code on this document, by title, as
   `textDocument/codeAction` lists them (the requirement quick fixes of GH #384, the `E310`/`W090`
   actions and the product-line fixes, each naming its code in `data.code`); none when there are none.
3. {#commands} The commands the explanation names, as `syscribe explain` lists them.
4. {#combined} The section follows whatever else the hover shows at that position (a field's
   documentation, an element summary), separated by a rule; alone when there is nothing else. A
   document with no diagnostic at the position hovers as before.
5. {#complete} A test fails if a code the tool can emit has no explanation in the catalogue or no
   section in the rule reference.
