---
type: PlanningItem
id: PI-DATA-366
name: "Data types with value constraints (GH #366, item 2)"
status: done
itemType: feature
achieves:
  - REQ-TRS-DATA-001
  - REQ-TRS-DATA-002
  - REQ-TRS-DATA-003
evidence:
  - ref: TC-TRS-DATA-001
  - ref: TC-TRS-DATA-002
  - ref: TC-TRS-DATA-003
  - path: repo:crates/syscribe-model/tests/data_types.rs
  - commit: 45d6b799
  - commit: f5909da8
tags:
  - data-types
---

Done: `range:`, `pattern:` and `default:` on an `AttributeDef` (`E680`), a default and a subtype within them (`E681`, `E683`), and bound values checked against the effective constraints with unit conversion (`E682`), in `crates/syscribe-model/src/data_types.rs`. The derived Class diagram with attribute, enumeration and operation compartments (items 1 and 3) is `REQ-TRS-VIS-034` / `TC-TRS-VIS-034`. Checking payload values in machine expressions and scenarios against the ranges followed under GH #571 (`f5909da8`, `REQ-TRS-DATA-004`).
