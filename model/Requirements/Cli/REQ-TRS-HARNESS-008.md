---
type: Requirement
id: REQ-TRS-HARNESS-008
name: "context tells why the requirements of a PlanningItem exist: the goals, the hazards and threats behind them, and the decision"
status: draft
reqDomain: software
reqClass: system
breakdownAdr: Decisions::HarnessADR
tags:
  - cli
  - mcp
  - agents
  - safety
---

For a `PlanningItem`, `syscribe context` and the MCP tool `context` shall add a section `why` to the briefing of
`REQ-TRS-HARNESS-007`, placed after `requirements` in the text form (GH #643):

1. {#goals} each `SafetyGoal` named by `derivedFromSafetyGoal` and each `CybersecurityGoal` named by
   `derivedFromCybersecurityGoal` on an `achieves:` requirement or on one of its `derivedFrom` ancestors, once,
   with its id, name, status, full text, integrity level (`asilLevel`, `silLevel`, `plLevel` or `calLevel`),
   `safeState` and `ftti`, the achieved requirements it explains (`of`) and, when an ancestor names it, that
   ancestor (`via`);
2. {#behind} after each goal, each of its `hazardousEvents:` (safety) or `threatScenarios:` (cybersecurity) as one
   entry with its id, name, status, its rating (`severity`, `exposure` and `controllability`, or
   `attackFeasibility` and `attackVector`) and one line made of its `operationalSituation` and the first prose
   line of its text; an entry that does not resolve shall be listed as unresolved;
3. {#decision} after the goals, for each `breakdownAdr` of an `achieves:` requirement, once, the text under the
   ADR's `Decision` heading up to the next heading of the same or a higher level, or the ADR's whole text when it
   has no such heading, with the requirements it breaks down (`of`);
4. {#budget} `why` shall have a share of 15 % of `--max-bytes`. When it exceeds the share, the decision texts shall
   be cut first and marked `textTruncated`, then entries shall be dropped from the end, so that a decision is
   dropped before a goal. Under the overall bound `why` shall be dropped after `verification` and before `hazards`.
   The truncation notice shall count the cut texts (`whyTextsCut`) and the dropped entries.
5. {#absent} When no achieved requirement has a goal or a decision text, the section shall be left out of the text
   and of the JSON, and for any element that is not a `PlanningItem` the briefing shall be unchanged.

The JSON gains only properties, so its `schemaVersion` stays `1.0`.

## Rationale

The strongest reason to model the analysis before the design is that whoever builds a part later knows why a
requirement is there. Before this, the briefing named the `breakdownAdr` without its text, showed a goal only at
`--depth 2` as one line among the upstream neighbours, and never showed the hazardous event or threat, so an agent
implementing a requirement could not see that it protects a person.
