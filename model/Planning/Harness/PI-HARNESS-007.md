---
type: PlanningItem
id: PI-HARNESS-007
name: "Step 2: agent-guide --harness claude-code|agents-md|cursor and the per-file drift gate"
status: done
itemType: task
parent: PI-HARNESS-005
achieves: [REQ-TRS-HARNESS-006]
evidence:
  - ref: TC-TRS-HARNESS-006
  - path: "repo:crates/syscribe/src/harness.rs"
tags:
  - agents
  - cli
---

`harness` (syscribe CLI) generates, merges and checks each harness's files: the Claude Code `settings.json` merge
keeps key order through an order-keeping JSON value, `.mdc` rules are written whole, and `--check <file>` works by
kind. `init --harness` passes through. Cursor hooks are deferred until their contract is confirmed.
