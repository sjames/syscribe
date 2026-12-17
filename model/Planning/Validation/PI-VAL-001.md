---
type: PlanningItem
id: PI-VAL-001
name: "Unknown keys inside a features: entry are silently ignored"
status: done
itemType: bug
extRef: "GH:553"
achieves: [REQ-TRS-SCHEMA-003]
tags:
  - validation
  - benchmark
evidence:
  - path: repo:crates/syscribe-model/src/feature_keys.rs
  - ref: TC-TRS-SCHEMA-003
---

Found by the authoring benchmark (`PI-BENCH-001`); GitHub #553. In run haiku-5-5 explicit, BENCH-EPL-001, the agent nested a `connections:` list inside a `features:` entry (`- name: userToFlashlight` / `type: Connection` / `connections: [...]`). `validate` reported 0 errors and 0 warnings, the connection was dropped, and the agent believed its model was complete.

`W047` (`REQ-TRS-SCHEMA-001`) covers only top-level frontmatter keys. The fix needs a derived requirement extending the unknown-key check to the keys of a `features:` entry. It could be the same `W047`, naming the entry, or a new code. It should not touch keys under `custom_fields:`. Grep the highest code in use before allocating a new one.
