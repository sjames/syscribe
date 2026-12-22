---
type: Requirement
id: REQ-TRS-PLANITEM-011
name: "A PlanningItem may declare priority: urgent, high, medium or low, checked by validate and by set"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-002
tags:
  - planning
  - cli
---

A `PlanningItem` shall accept an optional `priority:` whose value is one of `urgent`, `high`,
`medium` or `low` (GitHub's default Priority field, lowercased; GH #622, `ADR-SYS-PLANITEM-002`
decision 1). An absent `priority:` shall rank as `medium`.

1. {#enum} A `priority:` on a `PlanningItem` that is not one of the four values (another word, a
   capitalised value, a number) shall be error `E729`, and the message shall list the four values and
   name the nearest one when there is one (`normal` → `medium`, `P0` → `urgent`).
2. {#other-types} `priority:` on a software `PartDef`/`Part` shall keep its meaning as an integer
   scheduling priority (`REQ-TRS-BUD-004`, `E691`). On every other element type it shall stay `W047`.
3. {#set} `syscribe set <PI> priority=<value>` shall write the field, and shall refuse a value
   outside the four with `E729` before anything is written.
4. {#mcp} The MCP field specification of `PlanningItem` shall list `priority` with its four
   values; a guarded write that introduces `E729` shall be refused (`E729` is a gating error, unlike
   the other enum errors, because a wrong value silently reorders `next` for every agent).
5. {#discover} `syscribe template PlanningItem` shall show a commented `priority:` line, and
   `help PlanningItem`, `help next`, `help tasks`, `help --search priority`, `explain E729` (which
   names the `E691` meaning on a part), the agent guide, spec §23.12 and the validation catalogues
   (`prompts/spec/validation.md`, `docs/validation/rules.md`) shall describe it.

## Rationale

`next` cannot order by a value that differs per project (`ADR-SYS-PLANITEM-002`, open questions 1
and 2). A fixed vocabulary, taken from GitHub as `status:` and `itemType:` are, lets the template,
`set`, `explain` and the agent guide name the values.
