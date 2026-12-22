---
type: Requirement
id: REQ-TRS-CFGVAL-001
name: "validate reports a mandatory feature or a parent feature that a Configuration does not select"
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

For each `Configuration`, `validate` shall evaluate the effective selection (inherited, own and
derived abstract values) and shall report:

1. {#mandatory} `E216` for each feature with `mandatory: true` (or legacy `groupKind: mandatory`)
   that is not selected while its parent feature is selected, or, for a top-level feature, at all;
2. {#parent} one error per selected feature whose parent feature is not selected (code decided
   by `ADR-SYS-CFGVAL-001` open question 3).

The check shall not call the SAT solver, and its running time shall grow at most linearly with
the number of `FeatureDef` elements times the number of `Configuration` elements. A
`Configuration` that raises `W016` shall raise neither finding.

## Rationale

For a complete selection, validity is the evaluation of the feature-model formula under one
assignment; no search is needed (ADR-SYS-CFGVAL-001, Context).
