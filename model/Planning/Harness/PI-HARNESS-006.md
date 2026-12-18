---
type: PlanningItem
id: PI-HARNESS-006
name: "Step 2: the commit-msg backstop check-staged --commit-msg and its hook"
status: done
itemType: task
parent: PI-HARNESS-005
achieves: [REQ-TRS-HARNESS-005]
evidence:
  - ref: TC-TRS-HARNESS-005
  - path: "repo:crates/syscribe/src/checkstaged.rs"
  - path: "repo:crates/syscribe-model/src/agent_policy.rs"
tags:
  - agents
  - cli
---

`check-staged --commit-msg <file>` refuses an agent's commit of a protected path. The agent rule is
`agent_policy::commit_agent`, now shared by the `W760`/`W761` audit, answer provenance and this check. The path rule
is `Policy::protected_change`, with the audit's sidecar exemption. `--install-hook` installs `commit-msg` beside
`pre-commit`, and a plain run names the staged protected paths. `ADR-SYS-HARNESS-001` decision 2 is corrected.
