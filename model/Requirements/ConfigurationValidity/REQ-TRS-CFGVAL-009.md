---
type: Requirement
id: REQ-TRS-CFGVAL-009
name: "E216 is raised only for an explicitly deselected mandatory feature"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-002
tags:
  - variability
  - feature-model
  - validation
---

`E216` shall be raised for a `Configuration` only when a `mandatory` member is `false` in its own
or inherited `features:` while its parent is selected in the effective selection, or when a
`mandatory` top-level feature is `false` there. A `mandatory` member that the Configuration and its
ancestors do not name shall raise no `E216`. `feature-check --deep` (`E225`, `E758`) shall evaluate
the same effective selection, so that `validate` and `--deep` agree on every Configuration; a
`Configuration` with no selection (`W016`) shall be listed by neither. A redundant explicit entry
(naming what the tree implies) shall raise nothing.
