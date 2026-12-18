---
type: Requirement
id: REQ-TRS-LSP-029
name: "The command syscribe.validateAllConfigurations returns the summary of validate --all-configs"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - variability
---

The server shall offer the command `syscribe.validateAllConfigurations` through
`workspace/executeCommand`, returning a summary of every stored Configuration's projected
validation that a client can show.

## Behavior

- The command is advertised in `executeCommandProvider.commands` and takes no argument.
- The result is `{configurations, result, summary}`: `configurations` is the array `validate
  --all-configs --json` prints (`configuration`, `errors`, `warnings`, `gated`, `result` per
  Configuration, sorted by id), `result` the worst of them (`pass`, `gate` or `error`) and `summary`
  the closing line of `validate --all-configs` (`N configuration(s): a pass, b gate, c error`).
- It is computed by the same code as `validate --all-configs`, with no gate flags, over the model as
  diagnostics see it: the overlay of unsaved buffers included when `validateOnType` is on.
- It does not depend on the selected configuration, and nothing is written.
