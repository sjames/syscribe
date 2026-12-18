---
type: Requirement
id: REQ-TRS-LSP-025
name: "The client selects a configuration with syscribe.configuration, at initialize and live"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - variability
---

The server shall let the client select the product (`Configuration`) its answers are about, with
the setting `syscribe.configuration`, through standard LSP configuration mechanisms only.

## Behavior

- The value is read from `initializationOptions` and from every `workspace/didChangeConfiguration`,
  at the top level (`configuration`) or under a `syscribe` object (the shape of an editor's
  settings section). When a `didChangeConfiguration` carries no settings and the client declared
  `workspace.configuration`, the server asks for the `syscribe` section (`workspace/configuration`).
- The value is resolved as `validate --config` resolves its argument: a stored `Configuration` by id
  or qualified name, or a comma-separated set of features. An empty string or `null` selects the
  whole model.
- A change of the setting republishes the diagnostics of every open document, without a restart,
  and asks a client that supports it to refresh its code lenses. Setting the same value again
  changes nothing.
- A value that names nothing is reported once as a `window/showMessage` warning, with the message of
  `validate --config`, and the whole model is shown. A stored Configuration in a model with no
  feature model shows the whole model, as `validate --config` does.
- With no configuration selected, every answer of the server (diagnostics, hover, code lenses) is
  the one it gives without the setting, byte for byte.
- `validateOnType` and `validateDebounceMs` (`REQ-TRS-LSP-024`) stay read at initialize only.
- Nothing is written.
