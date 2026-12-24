---
type: Requirement
id: REQ-TRS-SAMPLE-005
name: "sample --base samples only what a Configuration leaves open, for staged chains and cross-tier consolidation"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-SAMPLE-000]
breakdownAdr: ADR-SYS-SAMPLE-001
tags:
  - variability
  - feature-model
  - binding-time
---

With `--base <CONF>`, `syscribe sample` shall take as its universe the features that `<CONF>` leaves open, take every decision of `<CONF>` and the selections of its `subConfigurations:` as fixed facts, and propose children with `derivedFrom: <CONF>` and the base's `subConfigurations:` that decide only open features (`ADR-SYS-SAMPLE-001` decision 6).

1. {#staged} **Staged base.** For a staged base the open features are those `residual --config <CONF>` lists as open; no proposal raises `E754`.
2. {#crosstier} **Cross-tier constraints.** In a model where a `requires:` or `excludes:` names a lower-tier feature, the command without `--base` writes nothing, names those constraints, and exits 1.
3. {#approved} **Base status.** A base that is not `approved` or `released` is refused with exit status 1, as `derivedFrom:` requires (`E215`).
4. {#authored} **Authored children.** The complete Configurations derived from `<CONF>` count as covering.

**Acceptance criteria:**
- On `examples/ple-fixture` with `--base CONF-PLF-BUILD-001`, every proposal derives from the base, decides no feature the base decided, raises no error once written, and a second run proposes nothing.
- With a consolidating base on the vehicle tier, a vehicle feature that `excludes:` a feature the consolidated pack selects is deselected in every proposal.
- On `examples/hple-multitier/vehicle/model` (where `Towing` requires the battery-pack tier's `FEAT-PACK-ACTIVE-COOLING`), `sample --t 2` without `--base` exits 1 naming that constraint, and with `--base CONF-VEHICLE-STD-001` it succeeds.
