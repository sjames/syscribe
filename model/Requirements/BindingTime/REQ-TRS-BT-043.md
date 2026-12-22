---
type: Requirement
id: REQ-TRS-BT-043
name: "A placeholder whose parameter is still open at a Configuration's stage is not reported unbound"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-BT-002
tags:
  - variability
  - binding-time
---

In a staged Configuration, a feature-parameter placeholder (in a `features:` entry, an `Attribute` value, an `AttributeDef` default, a body, a typed field, a tagged value, a machine or a step) whose parameter's window reaches a stage later than the Configuration's shall raise no `E243`/`W245` for that Configuration (`ADR-SYS-BT-002` decision 3), as `REQ-TRS-BT-020` does for `W017`.

**Acceptance criteria:**
- An approved element with an entry bound to a required `compile..load` parameter is silent at a `compile` Configuration that leaves the parameter unbound, under `validate` and `validate --config`.
- The same entry bound to a required `compile`-only parameter is still `E243`.
- `E242` for an entry active where its feature is undecided says *undecided* and names the Configuration's stage.
