---
type: PlanningItem
id: PI-KNOCKOUT-001
name: 'Knockout screens for design values (GH #585)'
status: in_progress
itemType: feature
achieves: [REQ-TRS-KNOCKOUT-001]
tags:
  - research
  - verification
evidence:
  - path: repo:crates/syscribe-model/src/knockout.rs
  - path: repo:crates/syscribe/src/knockout_cmd.rs
  - path: repo:crates/syscribe/tests/knockout.rs
  - path: repo:crates/syscribe/tests/knockout_example.rs
  - path: repo:examples/knockout/README.md
  - path: repo:docs/model-guide/knockout.md
  - ref: TC-TRS-KNOCKOUT-010
---

After gene-essentiality (knockout) screens: a value nothing notices when it changes is a value nothing verifies. Extends `mutate` from state machines to the specification itself.

Decided in `ADR-SYS-KNOCKOUT-001`; broken down into `REQ-TRS-KNOCKOUT-002`..`010` (draft), verified by `TC-TRS-KNOCKOUT-001`..`010`.

State: implemented — the `knockout` command (ladder, D1–D5, indicators, grades, score and `--min-score`, `--slack`, `--all-configs`, `--record`), `W333` behind `[references] knockout`, `knockout_ring`, the grades in `refs`/`trace`/`requirement-coverage`, the read-only MCP `knockout` tool, docs and the worked example `examples/knockout/`. Stays `in_progress` until the owner reviews the change and the derived requirements leave draft.
