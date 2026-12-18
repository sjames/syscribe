---
type: Requirement
id: REQ-TRS-LSP-030
name: "Every requirement quick fix is checked in memory before it is offered"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCodeActionsADR
tags:
  - codeaction
  - quickfix
---

`textDocument/codeAction` shall offer a quick fix for a finding only after applying its edit in
memory over the saved model with unsaved buffers overlaid, re-validating, and finding that the
finding it answers is gone and that no other finding is new.

## Behavior

- A file the fix creates may still carry the gaps every new element has until it is linked
  (`W005`, `W104`, `W007`); any other finding new to any file withdraws the fix.
- Each fix is a `WorkspaceEdit`; the server writes no file and reserves no id.
- A fix that creates or renames a file uses `CreateFile`/`RenameFile` resource operations and is
  offered only to a client that declares them in `workspace.workspaceEdit.resourceOperations`.
- Each title states the result: what is set or created, and which file is edited or created.
- The fix most likely to be right is `isPreferred`, and so is the only fix for a finding.
- When no sensible candidate exists, no fix is offered.
- With a configuration selected, candidates come from its projection and the check uses the
  projected findings.
- `context.only` is honoured: quick fixes are `quickfix`, the child refactor `refactor.extract`.
