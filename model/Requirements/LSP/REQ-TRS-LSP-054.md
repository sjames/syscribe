---
type: Requirement
id: REQ-TRS-LSP-054
name: "The language server and the VS Code extension serve the .sysml and .kerml files of a SysML submodel"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - vscode
  - sysmlv2
---

For a `.sysml` or `.kerml` file of a `sysmlSubmodel: true` package:

1. {#diagnostics} The server shall publish every finding `validate` reports on the file. A parse error (`W541`)
   that states a line and column shall be placed there. Any other finding shall be placed on the first name its
   message quotes that the text holds — a stable id at its occurrence, a qualified name at the declaration of
   that element — and a finding that names nothing in the file on its first line. No finding shall be given the
   frontmatter range of a Markdown file.
2. {#definition} Go to definition shall lead from a requirement id in `satisfy`/`verify` to the requirement, and
   from a name to the element it means, a relative name being looked up from the submodel package outward. The
   location of an element read from SysML text, as a definition or as a reference, shall be its declaration in
   that text, so find references on a requirement lists the SysML element that satisfies it there.
3. {#completion} After `satisfy` or `verify`, with or without `requirement` and an opening quote, completion
   shall offer the requirements of the model by stable id, each inserted in single quotes. Elsewhere in the file
   it shall offer nothing.
4. {#rename} Rename shall be refused in such a file with a message that says the text is never rewritten.
5. {#client} The VS Code extension shall start the language client for `.sysml` and `.kerml` files as well as
   Markdown, selecting them by file name, activate in a workspace that holds one, and report a change of one on
   disk to the server.

The model is the saved one: diagnostics of such a file follow a save.

## Rationale

GH #645. `validate` already reported findings on `.sysml` files, but the extension started the client for
Markdown only, and the server placed a finding by the frontmatter of a Markdown file and an element at the top
of its file. Syscribe keeps no position for an element read from SysML text, so the position is found in the
text; unsaved text is not validated because the file is parsed as a whole by the SysML v2 parser.
