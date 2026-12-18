---
type: Requirement
id: REQ-TRS-LSP-049
name: "A finding that involves another element carries relatedInformation pointing at it"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - diagnostics
---

The server shall attach `relatedInformation` to a diagnostic whose finding involves another element,
each entry a location in that element's file with a message saying what it is, so the user can jump
to it.

## Behavior

1. {#duplicate} `E101` (duplicate id): every other element with the same `id:`. `E108` (duplicate
   qualified name): every other element with the same qualified name.
2. {#breakdown} `E310` (derived requirement without `breakdownAdr:`): each parent its `derivedFrom:`
   names. `W303` (breakdown ADR still proposed): the ADR its `breakdownAdr:` names.
3. {#parent} `E312` (a parent requirement in a `satisfies:` list): each element whose `satisfies:`
   names the requirement.
4. {#escape} `E226`/`W019` (a reference escaping the selected configuration): the target the finding
   names, which is not active in it.
5. {#derived} The locations are derived from the model the diagnostics were computed over (the saved
   files with the unsaved buffers laid over them, GH #382) through the resolver, from the reference
   fields of the element the finding is on; the finding's message only tells apart two candidates of
   the same element. A finding with no such element carries none.
6. {#line} Each location is the other element's `id:` line, its range the id value; for a
   name-identified element (no `id:`) its `name:` line; a feature of a `featureTree:` sheet, its entry's
   line; an element with neither, the top of its file. The line is read from the same model as the
   diagnostics, so an unsaved buffer of the other element's file gives the line in that buffer (GH #386
   owner decision).
