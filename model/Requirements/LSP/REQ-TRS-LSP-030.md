---
type: Requirement
id: REQ-TRS-LSP-030
name: "Every requirement quick fix is checked in memory before it is offered"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

The server shall send the edit of a quick fix for a finding only after applying the edit in memory
over the saved model with unsaved buffers overlaid, re-validating, and finding that the finding it
answers is gone and that no other Error- or Warning-level finding is new.

## Behavior

- A file the fix creates may still carry the gaps every new element has until it is linked
  (`W005`, `W104`, `W007`); any other finding new to any file withdraws the fix.
- An Information-level (`I…`) finding the fix would add is not new: it withdraws no fix, and the
  "Create draft TestCase" check and the child refactor's title ignore it too (GH #384).
- Two actions are exempt from the strict check (`ADR-SYS-LSP-005`): "Create draft TestCase" may
  leave the `W002`/`W305` it answers (`REQ-TRS-LSP-032`), and "Create child requirement" is
  offered whatever it raises and names that in its title (`REQ-TRS-LSP-039`).
- The server advertises `codeActionProvider.resolveProvider: true`. A client that lists `edit` in
  `textDocument.codeAction.resolveSupport.properties` gets every candidate at once, unverified,
  with no `edit` and a `data.syscribeFix` naming it. `codeAction/resolve` then checks the candidate
  over the model as it is at that moment and returns it with its `edit`.
- A candidate that fails its check on resolve, or that the model no longer offers, comes back with
  no `edit`. A client that shows disabled actions gets the reason in `disabled.reason`; any other
  client gets it in a `window/showMessage` warning.
- A client without `edit` resolve support gets only the candidates that passed the check, each
  with its `edit`.
- Each fix is a `WorkspaceEdit`; the server writes no file and reserves no id.
- A fix that creates or renames a file uses `CreateFile`/`RenameFile` resource operations and is
  offered only to a client that declares them in `workspace.workspaceEdit.resourceOperations`.
- Each title states the result: what is set or created, and which file is edited or created.
- The fix most likely to be right is `isPreferred`, and so is the only fix for a finding.
- When no sensible candidate exists, no fix is offered.
- With a configuration selected, candidates come from its projection and the check uses the
  projected findings.
- `context.only` is honoured: quick fixes are `quickfix`, the child refactor `refactor.extract`.
