---
type: Requirement
id: REQ-TRS-HARNESS-007
name: "context briefs a PlanningItem with its requirements' text and ancestry, the satisfying design and its code, and the hazards, each within its own budget"
status: draft
reqDomain: software
reqClass: system
breakdownAdr: Decisions::HarnessADR
tags:
  - cli
  - mcp
  - agents
---

For a `PlanningItem`, `syscribe context` and the MCP tool `context` shall add to the briefing of
`REQ-TRS-CONTEXT-001` (`ADR-SYS-HARNESS-001` decision 6):

1. {#requirements} `requirements`: each `achieves:` requirement with its id, name, status, full text, its
   `breakdownAdr` (id, name, status) and its `derivedFrom` ancestors (id, name, status), nearest first;
2. {#ancestors} `ancestors`: the text of those ancestors, when it fits;
3. {#design} `design`: the elements that `satisfies:` those requirements, each with the requirements it satisfies and
   its `implementedBy:` entries;
4. {#hazards} `hazards`, most pressing first: the item's claim lease (`live`, `expired` or `undated`, with when
   it expires); `implementedBy:` paths an agent may not write under `[agents] protected_paths` (judged as `guard`
   judges them); and suspect links (`W090`, from the suspect-link scan) whose source or target is the item, one of
   those requirements or one of those elements.
5. {#budgets} Each of these sections shall have its own share of `--max-bytes` (requirements 30 %, ancestors 8 %,
   design 12 %, hazards 10 %); a requirement text longer than its share is cut and marked `textTruncated`. Under the
   overall bound they are dropped in the order downstream, upstream, parents, findings, ancestors, design,
   verification, hazards, requirements, planning, then the body, keeping the relative order of `REQ-TRS-CONTEXT-001`,
   and the truncation notice names each section and count that was left out.

The JSON gains only properties, so its `schemaVersion` stays `1.0`; for any other element the briefing is unchanged.
(GH #485.)
