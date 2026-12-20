---
type: Requirement
id: REQ-TRS-GENVAR-004
name: "params export, params check and generator plugins use one variability contract"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-GENVAR-001]
breakdownAdr: ADR-SYS-GEN-002
tags:
  - plugins
  - generators
  - variability
---

`params export`, `params check` and the generator request shall be computed from the same contract, so that they never disagree about a value, a state or what is open.

## Behavior

- **Parameters of an undecided feature.** `params export` includes the parameters of a feature that is `undecided`, subject to the same stage filter as any other parameter, because the system can still select the feature. The parameters of a `deselected` feature stay out of the file.
- **Implied selections.** The parameters of a mandatory feature no Configuration names, and of a parent selected through a selected child, are exported like those of any selected feature (`REQ-TRS-GENVAR-003`); such a parent's toggle names the child it is implied by.
- **Undecided is visible.** The values file keeps one boolean per feature toggle. An `undecided` feature is written as `false` with the comment `undecided`, distinct from a deselected one.
- **Hash.** `projection-hash` covers each item's state and openness, so a deselected and an undecided feature give different hashes.
- **Required values.** A required parameter of an undecided feature with no value, default or fallback makes the export fail, naming it, unless `--allow-open` is given (`REQ-TRS-BT-025`).
- **Schema and check.** `--schema` and `params check` accept exactly the keys the export writes.
- **Migration.** A values file exported before this change reports `W751` until it is regenerated; the release notes say so.

## Acceptance

With `Telemetry` left undecided at `load` in `examples/staged-configuration`, the `runtime` export contains its `mode` and `rateHz`; with it set to `false` at `load`, the export contains neither, and the two hashes differ.
