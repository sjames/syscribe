---
type: PlanningItem
id: PI-HARNESS-008
name: "Step 2: context briefs a PlanningItem with requirement text, design and hazards"
status: done
itemType: task
parent: PI-HARNESS-005
achieves: [REQ-TRS-HARNESS-007]
evidence:
  - ref: TC-TRS-HARNESS-007
  - path: "repo:crates/syscribe/src/context.rs"
tags:
  - agents
  - cli
  - mcp
---

`context` adds `requirements`, `ancestors`, `design` and `hazards` for a PlanningItem, each within its own share of
`--max-bytes`. The MCP `context` tool passes the model's configuration through.
