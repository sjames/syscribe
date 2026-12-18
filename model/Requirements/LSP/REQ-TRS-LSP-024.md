---
type: Requirement
id: REQ-TRS-LSP-024
name: "The saved file wins on save and close, and validateOnType turns unsaved-buffer validation off"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - diagnostics
---

The server shall treat the file on disk as the truth whenever the editor saves or closes a
document, and shall let the client turn the validation of unsaved buffers off.

## Behavior

- On `didSave` the document's buffer is replaced by the saved file (when it can be read), the model
  reloads in full (`REQ-TRS-LSP-007`) and every open document's diagnostics are republished.
  `didChangeWatchedFiles` reloads and republishes as before.
- On `didClose` the document leaves the overlay: its diagnostics are cleared, and when its unsaved
  text differed from the file, every other open document's diagnostics are recomputed from the
  saved state. The file on disk is never modified.
- The `initialize` request's `initializationOptions` may set `validateOnType` (boolean, default
  `true`) and `validateDebounceMs` (milliseconds, default 300; `SYSCRIBE_LSP_VALIDATE_DEBOUNCE_MS`
  overrides the default), at the top level or under a `syscribe` object (the shape of an editor's
  settings section). With `validateOnType: false` no overlay is used and `didChange` publishes
  nothing: diagnostics follow saved content only, as `REQ-TRS-LSP-002` describes. This supersedes
  `REQ-TRS-LSP-002`'s "not recomputed on `didChange` alone" for the default setting.
- Both options are read once, at `initialize`: a change takes effect when the server restarts
  (unlike `syscribe.configuration`, which changes live, `REQ-TRS-LSP-025`).
