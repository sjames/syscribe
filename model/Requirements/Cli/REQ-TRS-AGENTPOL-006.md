---
type: Requirement
id: REQ-TRS-AGENTPOL-006
name: "require_before_done judges the item as the write leaves it, and a done item keeps its proof"
status: draft
reqDomain: software
reqClass: system
tags:
  - cli
  - agents
  - mcp
---

`[agents] require_before_done` (`REQ-TRS-AGENTPOL-001`) shall judge a write that sets a PlanningItem
`status: done` on the item as that write leaves it, with every field the write sets applied, not on
the item as it was before the write (GH #597).

## Behaviour

- An MCP `update_element` call, or one `update` operation of `apply_changes`, that sets `evidence`
  and `status: done` together is judged with that evidence: real evidence passes, as the same change
  split into two operations does.
- The same holds for `create_element` and a `create` operation that creates an item already `done`:
  the new item's own evidence is judged, so an item whose only evidence is waived is refused like
  an update.
- An item whose only evidence is waived, or whose evidence the write removes, is still refused.
- The refusal names why the item has no proof: no `evidence:` entry, only waived entries (each
  named), or no unwaived entry that resolves (`REQ-TRS-PLANITEM-010`).
- The CLI `set` takes one operation per call, so the evidence a `set ... status=done` is judged by
  is already in the file.

## An item already done (GH #603)

- A write to a PlanningItem that is already `done` and stays `done` (one that sets no `status`, or
  sets `done` again) shall be refused when it leaves the item with no proof that it had before:
  the write removes its evidence, empties the list, or waives the entries that were its proof, so
  the item raises an `E719` it did not raise before. This holds under `evidence` and under
  `validate`, in `update_element` and an `apply_changes` `update` operation.
- Replacing the evidence with other resolving evidence is not refused.
- A write to a done item that already raised `E719` before the write is not refused: that write is
  not the one that lost the proof.
- The CLI `set` refuses every error it would introduce, so it refuses such a change for anyone.
