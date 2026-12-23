---
type: Requirement
id: REQ-TRS-FEATLIFE-002
name: "A deprecated or retired feature names its replacement with replacedBy:"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-FEATLIFE-000]
breakdownAdr: ADR-SYS-FEATLIFE-001
tags:
  - variability
  - feature-model
---

Syscribe shall accept `replacedBy:`, a string or a list of `FeatureDef` references resolved like `requires:`, on a `deprecated` or `retired` feature, and shall report `E258` for an entry that names no `FeatureDef`, names the feature itself or a `retired` feature, or appears on a `proposed` or `active` feature (`ADR-SYS-FEATLIFE-001` decision 2).

**Acceptance criteria:**
- `replacedBy: [FEAT-X]` on a deprecated feature, where `FEAT-X` is active, validates clean.
- `replacedBy:` naming an unknown feature, the feature itself, a retired feature, or set on an active feature, is each `E258`.
- `replacedBy:` naming a deprecated feature whose own `replacedBy:` names an active one is accepted, and `feature <F>` shows the active end of the chain.
