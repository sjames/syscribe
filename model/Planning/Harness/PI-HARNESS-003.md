---
type: PlanningItem
id: PI-HARNESS-003
name: "Step 1: claim leases ([agents] claim_ttl)"
status: done
itemType: task
parent: PI-HARNESS-001
achieves: [REQ-TRS-HARNESS-003]
evidence:
  - ref: TC-TRS-HARNESS-003
  - path: "repo:crates/syscribe-model/src/claim_lease.rs"
tags:
  - agents
  - planning
---

`claim_lease` (syscribe-model) judges a claim live or expired from `claimedAt` and `[agents] claim_ttl` (parsed by
the `[ids] reservation_ttl` parser; malformed is `W762`). `next`, `W311`, `claim` (takeover), `show` and
`list --json` use it.
