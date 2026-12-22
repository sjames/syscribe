---
type: Requirement
id: REQ-TRS-PLANITEM-020
name: "Under the agent policy, an agent may add acceptance criteria but a write by an agent that removes or rewords one is refused"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-003
tags:
  - planning
  - agents
---

When the `[agents]` policy is configured, a write by an agent (CLI content guard and MCP guarded write)
that removes an `acceptance:` entry from a `PlanningItem`, or changes the `text` of an entry, shall be
refused with nothing written, and the message shall say that a person removes or rewords a criterion
and that the agent can record a question with `set <PI> question.add` (`ADR-SYS-PLANITEM-003`
decision 8).

1. {#free} Adding an entry and reordering entries shall not be refused.
2. {#move} Moving or renaming the item with `move` shall not be refused.
3. {#person} The same write by a person (`--as-human`, or no agent actor under the policy) shall not be
   refused.

## Rationale

The check exists because agents report work as complete with a part missing (GH #624). An agent that
can delete the criterion it did not meet defeats the check, so, as in harnesses that let the worker
only mark the list, a person changes the list.
