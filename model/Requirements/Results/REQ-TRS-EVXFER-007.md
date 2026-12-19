---
type: Requirement
id: REQ-TRS-EVXFER-007
name: "A baseline manifest discloses transferred evidence, and baseline create --no-transferred excludes it"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-EVXFER-001]
breakdownAdr: ADR-SYS-EVXFER-001
tags:
  - results
  - variability
---

A release baseline seals model content, not results, so its seal shall not change; its manifest's readiness snapshot shall say whether it rests on transferred evidence.

## Behavior

- With transfer on, or with `--no-transferred`, the manifest's `readiness` gains `evidenceTransfer: {mode, excluded, transferredVerdicts?, sources?}`: the mode in force; whether `--no-transferred` took the readiness counts with transfer off; and, for a `frozenScope.config` baseline (unless excluded), the number of transferred records that Configuration's verdicts rest on and their source Configurations. With transfer off and no flag the manifest is unchanged.
- A `released` baseline may rely on transferred evidence (owner decision 8); `baseline create --no-transferred` excludes it for that release.

## Documentation

The baselines guide and the `baseline` help.
