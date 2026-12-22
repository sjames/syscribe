---
type: Requirement
id: REQ-TRS-CFGVAL-003
name: "validate reports requires and excludes constraints that a Configuration violates"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-001
tags:
  - variability
  - feature-model
  - validation
---

`validate` shall report `E219` for each selected feature whose `requires:` target is not selected
and `E220` for each selected feature whose `excludes:` target is also selected, in every
`Configuration`, with the same messages and the same staged-Configuration exceptions as
`feature-check`, which shall continue to report them.

## Rationale

ISO/IEC 26580 does not separate cross-tree constraints from the tree. A sub-Configuration
(`subConfigurations:`) that violates a `requires:` passes `E518` today because `E518` reads
`validate` errors and `E225`, and neither covers `requires:`/`excludes:`.
