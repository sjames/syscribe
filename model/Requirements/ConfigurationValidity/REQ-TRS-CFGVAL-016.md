---
type: Requirement
id: REQ-TRS-CFGVAL-016
name: "An inherited binding is dropped when the effective selection of the Configuration deselects its feature"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-003
tags:
  - variability
  - configuration
  - validation
---

A `parameterBindings:` entry that a `Configuration` inherits through `derivedFrom:` shall be left
out of its effective bindings when the Configuration's effective selection (`REQ-TRS-CFGVAL-007`)
deselects the entry's feature, and shall then raise no `E203` on the Configuration. A binding the
Configuration writes itself for a deselected feature shall still raise `E203`. A feature that a
later stage can still select (`REQ-TRS-GENVAR-005`) is not deselected and keeps its inherited
bindings.

## Rationale

`ADR-SYS-CFGVAL-003` decision 5. Today an inherited binding is dropped only when the child's own
`features:` sets that exact feature to `false`; when an override deselects it through the feature
tree (the child switches off the only selected child of a parent, whose mandatory member then
follows the parent) the binding is kept and the child gets `E203` for an entry it never wrote.

**Acceptance criteria:**
- Base selects `Nav::Map` and binds `Nav::Gps.rate` (`Gps` mandatory under `Nav`); a child that
  sets `Nav::Map: false` has no `E203` and no `Nav::Gps.rate` in `show`/`configure --json`.
- The same child that binds `Nav::Gps.rate` itself has `E203`.
