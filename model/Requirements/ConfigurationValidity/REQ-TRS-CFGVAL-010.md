---
type: Requirement
id: REQ-TRS-CFGVAL-010
name: "configure applies the same open set and effective selection as validate"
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

`configure <Configuration>` shall treat as fixed every feature of the effective selection of
`REQ-TRS-CFGVAL-007` and as deselected every other feature outside the open set of
`REQ-TRS-CFGVAL-004`, so that `satisfiable: true` holds for a complete `Configuration` exactly when
`validate` raises none of `E216`–`E220`/`E244` for it and `feature-check --deep` raises no `E225`.
Forced and free features shall be reported over the open features only. An explicit option shall
request the partial-assignment reading in which every feature the Configuration does not name is
open. The text and `--json` outputs shall give each selection's source.
