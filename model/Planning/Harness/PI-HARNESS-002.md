---
type: PlanningItem
id: PI-HARNESS-002
name: "Step 1: guard <path> and the Claude Code PreToolUse adapter guard --hook claude-code"
status: done
itemType: task
parent: PI-HARNESS-001
achieves: [REQ-TRS-HARNESS-001, REQ-TRS-HARNESS-002]
evidence:
  - ref: TC-TRS-HARNESS-001
  - ref: TC-TRS-HARNESS-002
  - path: "repo:crates/syscribe/src/guard.rs"
tags:
  - agents
  - cli
---

`syscribe guard <path>…` applies `[agents] protected_paths` with the write guard's own matching
(`policy_gate::path_candidates`, shared with the guarded-write engine) and wording. `--hook claude-code` reads the
`PreToolUse` input on stdin, denies a protected Write/Edit/MultiEdit/NotebookEdit in the hook's JSON form (exit 0),
stays silent to allow, and fails closed (exit 2) on anything it cannot judge. It is dispatched before any model
work and reads only `.syscribe.toml`.
