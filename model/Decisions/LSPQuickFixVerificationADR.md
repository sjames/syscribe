---
type: ADR
id: ADR-SYS-LSP-005
name: "LSP quick fixes — verified in memory before they are offered, lazily through codeAction/resolve"
status: accepted
tags:
  - lsp
  - editor
  - codeaction
  - quickfix
amendments:
  - date: 2026-12-18
    by: sjames
    reason: 'Information-level (I) findings a fix would add do not withhold it (owner decision, GH #384)'
    kind: clarification
---

## Context

`ADR-SYS-LSP-003` scoped `textDocument/codeAction` to two diagnostics, `E310` and `W090`, and
rejected "a general quick-fix framework": most findings have no single correct fix, and a framework
whose long tail is half-finished would make every fix less trustworthy.

GH #384 built quick fixes for the findings authors meet most often on requirements (`W001`,
`W002`/`W305`, `W300`, `W005`, `E310`, unresolved references, id patterns, statuses) and a
"Create child requirement" refactor (`REQ-TRS-LSP-030`..`039`). That is the framework
`ADR-SYS-LSP-003` ruled out. What makes it acceptable is a check that `ADR-SYS-LSP-003` did not
have: no fix is offered on the author's say-so; each is applied to the model in memory and
re-validated first. This ADR records that rule, the two places the owner relaxed it, and how the
check is kept off the latency of the lightbulb.

`supersedes:` replaces a whole ADR: the superseded ADR is set to `status: superseded` (`W313`), and
an element whose `breakdownAdr:` names it is told to cite the successor (`W314`). The rest of
`ADR-SYS-LSP-003` stays in force: the display-only lens counts, the `E310` per-ADR `WorkspaceEdit`
action, the `W090` "Accept as reviewed" command through `workspace/executeCommand`, and no dry-run
step for a code action. So this ADR does **not** set `supersedes:`. It replaces only the scope rule
of `ADR-SYS-LSP-003` ("Two diagnostics, not a general quick-fix framework" and "No other
diagnostics get a v3 quick-fix") and leaves every other part of it as decided.

## Decision

**1. A quick fix is verified in memory before it is offered.** Each candidate fix is a
`WorkspaceEdit`. The server applies it to an in-memory copy of the model as diagnostics see it: the
saved files, the unsaved buffers laid over them (GH #382), and, with a configuration selected, its
projection (GH #383). It then validates the copy. The fix is offered only if the finding it answers
has gone from the document and no finding is new anywhere; an Information-level (`I…`) finding does
not count as new, so it never withholds a fix and no title names it. A file the fix creates may carry the
gaps every new element has until it is linked (`W005`, `W104`, `W007`) and nothing else. When no
candidate passes, no fix is offered. A guideline with no mechanical fix (`W001` on more than one
sentence) is shown as a disabled action with its reason, only to a client that shows disabled
actions. The server writes no file.

**2. Two exceptions, both decided by the owner (GH #384):**

- **"Create draft TestCase"** (`W002`/`W305`) creates a `status: draft` TestCase whose scenario is
  a `scaffold-gherkin` stub. A draft does not verify, so the finding remains until someone writes
  the scenario and activates the test case. The action is offered when the only findings left are
  that `W002`/`W305` and the leftovers allowed on new files. Its title says so: "Create draft
  TestCase TC-… (L1) verifying REQ-…: new file …; activate it when written".
- **"Create child requirement"** (`refactor.extract`) answers no finding. It is always offered
  when a child can be created. It is still applied in memory, and its title names each finding it
  would raise, for example "…; the parent will need an integration-level test (W305)".

**3. Creating and renaming files depend on the client.** A fix that creates or renames a file
uses `CreateFile`/`RenameFile` resource operations and is offered only to a client that lists them
in `workspace.workspaceEdit.resourceOperations`. Every other client still gets the fixes that only
edit existing files.

**4. Ids are allocated without reserving.** A created element takes the next free id of its area,
counted as `next-id` counts it. Ids held by live reservations are skipped. The server reserves
nothing: offering a fix is not a claim on an id, and a fix the author never picks must leave no
reservation behind. If the id is taken before the fix is applied, the stale candidate is refused
(point 5) or its file creation fails, so nothing is overwritten.

**5. Verification is lazy where the client allows it.** The server advertises
`codeActionProvider.resolveProvider: true`.

- If the client lists `edit` in `textDocument.codeAction.resolveSupport.properties`, a
  `textDocument/codeAction` request returns the candidates at once. They are not verified and carry
  no `edit`, and `data.syscribeFix` names each one: its document and its title. The child refactor
  is the one action checked at listing time, because its title names what it raises.
- `codeAction/resolve` recomputes the candidate over the model as it is then, applies its check
  and returns it with its `edit`. A candidate that fails its check, or that the model no longer
  offers, comes back with no edit. A client that shows disabled actions gets the reason as
  `disabled.reason`. Any other client gets the reason in a `window/showMessage` warning ("…: not
  applied. <reason>"). In both cases the client applies nothing.
- A client without `edit` resolve support keeps the eager path: every candidate is verified (in
  parallel) before the list is returned, and only those that pass are listed, with their edits.

## Consequences

- The scope of code actions is now the findings named in `REQ-TRS-LSP-030`..`039`. New fixes need
  no new ADR if they keep the check in point 1. An exception like those in point 2 needs the
  owner's decision, recorded in this ADR or an amendment to it.
- `REQ-TRS-LSP-030` states the general rule, the resolve protocol and the eager fallback.
  `REQ-TRS-LSP-032` states the draft TestCase and `REQ-TRS-LSP-039` the child refactor. Each
  derives from `REQ-TRS-LSP-000` with this ADR as its `breakdownAdr`.
- A resolving client gets the lightbulb with one validation of the model, not one per candidate.
  The cost of verification moves to the click, where it is paid once.
- A resolving client may list a fix that later turns out not to hold. It is then shown disabled,
  or explained in a message, and never applied. An eager client never sees such a fix.
- The scaffolded draft TestCase is real but unfinished. Coverage (`W002`/`W305`) is credited only
  when a person writes the scenario and sets `status: active`.
- `ADR-SYS-LSP-003` remains `accepted`, and so do its lens, `E310` and `W090` decisions. Its scope
  rule is replaced by this ADR, which says so here rather than through `supersedes:`.

## Alternatives

- **Keep `ADR-SYS-LSP-003`'s two-diagnostic scope.** Rejected. Its concern was that fixes would be
  untrustworthy. Point 1 answers that concern directly, and the common findings it left unfixed are
  the ones authors meet most.
- **Supersede `ADR-SYS-LSP-003` with `supersedes:`.** Rejected. That would mark the whole ADR
  superseded, including its lens and `W090` decisions, which still stand. It would also make every
  non-draft requirement citing it raise `W314`.
- **Offer unverified fixes and let the diagnostics catch mistakes.** Rejected. A fix that trades one
  finding for another is worse than none, because the author has to undo it.
- **Create an active TestCase.** Rejected by the owner. An active test case whose scenario is a stub
  credits coverage that does not exist.
- **Apply the strict check to the child refactor.** Rejected by the owner. A child requirement
  always changes the parent's coverage obligations (a parent needs an integration-level test,
  `W305`), so the refactor would almost never be offered. Naming the consequence in the title
  serves the author better.
- **Reserve the id when the fix is listed.** Rejected. Listing is not choosing, and reservations
  from fixes nobody picked would pile up.
- **Always verify eagerly.** Kept only as the fallback. On a large model every candidate costs one
  validation, which delays the lightbulb by the number of candidates.
- **Verify lazily for every client.** Not possible. A client without `edit` resolve support applies
  the action exactly as it was listed.
