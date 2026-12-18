---
type: Requirement
id: REQ-TRS-LSP-045
name: "documentSymbol gives the outline: the element, its fields, headings, Gherkin scenarios and StateDef states"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - editor
---

The server shall answer `textDocument/documentSymbol` with a hierarchical outline of the document
(`DocumentSymbol[]`).

## Behavior

1. {#root} One root symbol per document: the element, named as a hierarchy item is named
   (`REQ-TRS-LSP-042#item`: an id-identified type's stable id, else its name, else its file stem), with the type and label as `detail` and the kind of its type
   (`REQ-TRS-LSP-047`). Its range is the whole document. A file with no frontmatter gives the body
   symbols at the top level.
2. {#fields} Each top-level frontmatter key is a child symbol (`Field`) with its inline value as
   `detail`, spanning the key's lines.
3. {#states} For a `StateDef` or `State`, each `subStates:` entry is a symbol (`EnumMember`) named by
   its `name:`, nested as the states nest, with its transitions as child symbols (`Event`, named
   `→ <target>`).
4. {#body} Markdown headings are symbols (`String`), nested by level, each spanning its section.
5. {#scenarios} In the body, outside non-Gherkin fences, `Feature:` (`Module`), `Rule:`
   (`Namespace`), `Background:`, `Scenario:` and `Scenario Outline:` (`Method`) lines are symbols,
   named by their title as written and nested Feature › Rule › Scenario, under the heading they
   appear in. A TestCase's scenarios are listed in document order.
6. {#buffer} The outline is that of the document as the editor holds it. Nothing is written.
