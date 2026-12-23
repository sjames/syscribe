---
type: Requirement
id: REQ-TRS-BT-050
name: "The generator contract lists each rule that the open items can break as a guard"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-GEN-003
tags:
  - variability
  - binding-time
  - generators
---

The resolved variability contract sent to a generator shall carry `guards[]`, one entry for each feature rule (parent, group cardinality, `requires:`, `excludes:`) and each `parameterConstraints:` entry that the items still open at the contract's stage can break, with the keys `id`, `kind`, `severity`, `status`, `items`, `checkAt`, `expr` and `example` (`ADR-SYS-GEN-003` decision 2).

1. {#same} **One computation.** The set and the `status` of the entries are those of `residual --json` `breakable[]` for the same Configuration and stage.
2. {#id} **Stable id.** A constraint's id is its `parameterConstraints:` id; a feature rule's id is `rule:<kind>:<FEAT-id>` followed by `:<FEAT-id>` for a second feature, identical across runs of the same model.
3. {#items} **Items.** `items` lists every open feature and parameter the rule reads, the features of its `appliesWhen:` included.
4. {#checkat} **Stages.** `checkAt` lists, in vocabulary order, the stages after the contract's stage at which one of `items` can still be bound.
5. {#additive} **Additive.** `guards` is omitted when empty, so the `contractHash` of a model with no open rule is unchanged.

**Acceptance criteria:**
- `generate aconfig --config CONF-UAV-BUILD-001 --print-request` in `examples/generators/aconfig` lists three guards: the `requires` and `excludes` rules and `PC-UAV-GEOFENCE-RATE`; at `CONF-UAV-DEPLOY-001` it lists `PC-UAV-GEOFENCE-RATE` only, with `items` containing both `Features::Telemetry.rateHz` and `Features::Geofence`.
- Two runs give byte-identical `guards[]`.
- The `contractHash` of `model/` is the same before and after the change.
