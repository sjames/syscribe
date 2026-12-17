---
type: Requirement
id: REQ-TRS-BUD-007
name: "A margin requirement is verified by the budget roll-up"
status: draft
reqDomain: software
reqClass: system
tags:
  - budgets
---

A native `Requirement` shall be able to name the budgets that verify it, so that a margin requirement is verified by the roll-up of `syscribe budgets` rather than by a TestCase (GH #565, the last item of GH #368).

## Behavior

- `budgetChecks:` on a `Requirement` is a list of `{element, resource, maxUtilisation?}`. `element` names a hardware `PartDef`/`Part` and resolves like `satisfies:`; `resource` is `ram`, `flash`, `nvm` or `cpu`; `maxUtilisation` is a percentage from 0 to 100.
- Without `maxUtilisation` the limit is the one the roll-up already uses for that part and resource: its `margin` (memory) or its bound × `cpuMargin` (cpu), else `[budgets] margin`. With it, a check passes when the utilisation (use / capacity, or the CPU utilisation) is at most `maxUtilisation` %, whatever the part's own margin.
- A malformed list or entry, an `element` that does not resolve, or an element that declares no capacity for the resource (no `<resource>Capacity`; no `cpuMargin` or `scheduling` for `cpu`) is `E694`. `budgetChecks:` on any other type is `W047`.
- A check whose roll-up has nothing to count (no contributor declares the resource; no task for `cpu`) has no data: it neither passes nor fails.
- A check above its limit is `W694`, naming the requirement, the element, the resource, the utilisation and the limit.
- A requirement with `verificationMethod: analysis` whose checks all pass is verified by the roll-up: `W002`, `W003` and the leaf branch of `W310` are not raised for it, and a `rollup` parent counts it as a covered leaf. With another `verificationMethod`, or when a check fails or has no data, the checks are reported but do not stand in for a TestCase.
- `requirement-coverage` (with or without `--config`, evaluated on the projected model) shows such a requirement as `budget-pass` or `budget-fail` with each check; `trace` and `show` list the checks and their result; `budgets --json` lists, per row, the requirements that check it.
- `health`, `matrix` and `who-verifies` apply the same rule, through one shared helper (`budgets::verified_by_budget`), and say that the verification is budget analysis, not a TestCase (GH #570): `health` does not count such a requirement as unverified and reports how many are verified by budget analysis; a `matrix` cell (and a flat-view row) with no non-draft TestCase covering it is `budget`, counted as covered, the roll-up evaluated on each configuration's projected model; `who-verifies` prints a budget analysis section with each check. Whether budget analysis counts as integration-level evidence for a parent (`W305`) is not decided here: `W305` still asks a parent for an integration TestCase.
