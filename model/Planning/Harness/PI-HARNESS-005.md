---
type: PlanningItem
id: PI-HARNESS-005
name: "Step 2: generated harness configuration, a richer context, agent-guide --check as a gate"
status: done
itemType: task
parent: PI-HARNESS-001
tags:
  - agents
  - cli
---

`ADR-SYS-HARNESS-001` decisions 4 and 6, and the owner's 2026-12-18 decision 3:

- `agent-guide` generates, per harness: the Claude Code `CLAUDE.md` block plus a `.claude/settings.json` hook
  snippet wiring `guard --hook claude-code` and `check-staged`; `AGENTS.md`; a Cursor `.cursor/rules/syscribe.mdc`
  rule plus its hook wiring (verify each harness's current hook contract when building its adapter);
- `context` gains the full text of each `achieves:` requirement with its ancestors and `breakdownAdr`, the
  satisfying elements with their `implementedBy:` paths, and the hazards (suspect links, protected paths), each
  section with its own byte budget;
- `agent-guide --check` is wired into the generated hook and CI configuration.

Split into PI-HARNESS-006 (the commit-msg backstop, the owner decision of 2026-12-18), PI-HARNESS-007 (harness
configuration) and PI-HARNESS-008 (the richer `context`).
