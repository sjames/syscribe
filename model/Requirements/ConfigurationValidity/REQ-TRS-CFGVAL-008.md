---
type: Requirement
id: REQ-TRS-CFGVAL-008
name: "Projection, matrix, build-config and parameter checks read the effective selection"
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

`--config` projection and every `appliesWhen:` evaluation (`list`, `export`, `validate --config`,
`validate --all-configs`, `why-active`, `trace`, `why`, `who-verifies`, `refs`, `links`),
`matrix` (incl. `--features`), `build-config` (`buildExports`, `buildVar`), `show <Configuration>`,
`E203`, `W017`, `E519`, `E523`, `W513`, `W011` and `W012` shall read the effective selection of
`REQ-TRS-CFGVAL-007`. For the `CONF-SCR-LEAF` case of `ADR-SYS-CFGVAL-002` (a Configuration naming
only `Nav::Gps` and `Nav::Map`), an element with `appliesWhen: Features::Nav` shall be active and
`build-config` shall emit the `whenSelected` value of `Nav`'s `buildExports`.

At a staged Configuration, an element gated on a `mandatory` member of an undecided feature shall
be variant-retained, not dropped.

`show <Configuration>` (text and `--json` `featureSelections`) and `configure` (text and
`provenance.selections`) shall give each selection's source — `own`, `inherited`, `abstract`,
`implied` with the selected child, or `mandatory` — and `matrix --features` shall show a selection
the tree implies as `(✓)`, apart from an authored `✓`. `params export` shall produce the same
`projection-hash` for a Configuration as before this requirement.

A stage view other than the Configuration's own stage (`matrix --stage`) shall apply its open set to
the closure taken at the Configuration's own stage; the closure is not recomputed per view (owner
decision 2026-12-22).
