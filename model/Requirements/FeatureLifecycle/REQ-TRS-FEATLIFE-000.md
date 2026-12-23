---
type: Requirement
id: REQ-TRS-FEATLIFE-000
name: "A feature of the catalogue can be proposed, deprecated and retired without breaking the products that use it"
status: draft
reqDomain: software
reqClass: stakeholder
tags:
  - variability
  - feature-model
---

Syscribe shall let a product line record the lifecycle state of each feature of its catalogue, and shall report every Configuration, feature and design element that the state of a feature affects, so that a feature is withdrawn in reviewed steps instead of by a deletion that breaks every reference to it in one commit.

## Rationale

ISO/IEC 26580:2021 treats the feature catalogue as a managed asset under change management (GH #620 item 3). Today a `FeatureDef` has no state: `status:` is accepted with any value and read by nothing, and removing a feature turns every reference into `E239`, `E209` or `E212` at once. Decision: `ADR-SYS-FEATLIFE-001`.
