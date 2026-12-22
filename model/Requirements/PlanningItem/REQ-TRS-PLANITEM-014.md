---
type: Requirement
id: REQ-TRS-PLANITEM-014
name: "list filters PlanningItems by priority, and list, steps, show and context display the own and effective priority"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-002
tags:
  - planning
  - cli
---

The read commands shall show a PlanningItem's priority (`ADR-SYS-PLANITEM-002` decision 5).

1. {#list-filter} `syscribe list PlanningItem --priority <level>[,<level>]` shall keep the items whose
   own priority is one of the levels; `medium` shall also match an item with no `priority:`. A level
   outside the four shall be a usage error (exit 1) that lists them.
2. {#list-json} `list --json` shall carry `priority` and `effectivePriority` for each PlanningItem.
3. {#steps} `syscribe steps <PI>` shall mark each node whose effective priority is not `medium`
   (`[high]`, or `[urgent, raised by PI-X]`), and `steps --json` shall carry `priority`,
   `effectivePriority` and `raisedBy` for each node.
4. {#show} `show <PI>` and `context <PI>` shall print the own priority, the effective priority and
   `raisedBy` when it is set.

## Rationale

A person reviewing the backlog needs to see what was set and what the tool derived from it, and to
find the items set to a level. The filter matches the written value, as `--status` does; `next` is
the view of the effective priority.
