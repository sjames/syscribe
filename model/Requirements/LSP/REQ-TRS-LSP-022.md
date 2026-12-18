---
type: Requirement
id: REQ-TRS-LSP-022
name: "Unsaved buffers are validated through an overlay on the saved model, after a debounce"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - diagnostics
---

The server shall validate the open documents as the editor holds them, without their being saved:
the text of every open document that differs from its file is laid over the saved model in memory,
and the findings of that model are published as diagnostics.

## Behavior

- The server keeps the text of each open document (`didOpen`, `didChange`). A document whose text
  differs from its file, or that has no file yet, is part of the overlay; one whose text equals its
  file again (an edit undone) no longer is.
- After a `didChange`, the server waits until the document has been idle for the debounce
  (`validateDebounceMs`, default 300 ms; an initialization option, `REQ-TRS-LSP-024`). A newer
  edit, save, close or reload restarts the wait, and a pass started before it publishes nothing.
- When the debounce ends, only the changed document is parsed again: its elements replace that
  file's elements in a copy of the loaded model. A document that takes part in a walker pass needing
  the rest of the model (an `Overlay` file, an `importedFrom:` package, a file with `locale:`,
  `qualifiedName:` or `about:`, a package handed to `sysmlSubmodel:`, `foreignFormat:` or
  `annotationFormat:`) is validated by re-walking the model with the buffers in place of the files.
  Either way the findings equal those the same text gives once saved.
- The findings for the changed document are published first, then, in the same pass, those of
  every other open document whose diagnostics changed (the dependents: a child requirement whose
  `derivedFrom:` no longer resolves after its parent's id was edited).
- Diagnostics carry the document's version (`publishDiagnostics.version`).
- A new file that is open but not yet saved under the model root is validated as part of the model.
- The model that `definition`, `references`, `rename`, `codeLens`, `codeAction` and the custom
  requests read stays the saved state (`REQ-TRS-LSP-007`); only diagnostics use the overlay.
- Nothing is written to disk.
