---
type: Requirement
id: REQ-TRS-PLANITEM-010
name: "A waived evidence entry is called waived where it is added and where done is judged"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: Decisions::PlanningItemADR
tags:
  - planning
  - cli
---

An `evidence:` entry that carries a `rationale:` is a waiver (`REQ-TRS-PLANITEM-005`) and never
counts as proof that a leaf item is done (`REQ-TRS-PLANITEM-006`). Every place that adds evidence
or judges a done item shall say so plainly (GH #593).

## Behaviour

- `set <PI> evidence.add ref=|path=|commit=<…> rationale=<text>` still records the entry, and
  reports it as a waived evidence entry with a note that it does not count as proof that the item
  is done (`E719`) and that it is recorded as proof without `rationale=`. The note is printed under
  `--dry-run` too. Without `rationale=` nothing is said about waivers.
- The `E719` message and the `require_before_done` refusal (`REQ-TRS-AGENTPOL-006`) say why the
  item has no proof: it has no `evidence:` entry; its only evidence is waived, naming each waived
  entry (`ref: …`, `path: …` or `commit: …`); or none of its unwaived entries resolves, naming the
  waived ones.

## Rationale

`set` refuses an entry whose target does not resolve, so a `rationale=` given to it can only turn
real proof into a waiver. Keeping `rationale=` (the qualified behaviour of `evidence.add`) and
naming the consequence where it happens and where it bites is the least surprising fix.
