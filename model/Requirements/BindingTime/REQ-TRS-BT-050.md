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
4. {#checkat} **Stages.** `checkAt` lists, in vocabulary order, the stages after the contract's stage at which one of `items` can still be bound, and `runtime` itself when the contract's stage is `runtime` and an item's window contains it.
5. {#additive} **Additive.** `guards` is omitted when empty, so the `contractHash` of a model with no open rule is unchanged.
6. {#stage} **Stage option.** With `generate --stage S` the guards are those of the Configuration taken at stage `S`.
7. {#residual} **Residual.** Each `residual --json` `breakable[]` entry carries the `guard` id, `checkAt` and `expr` of its guard, and `reason` when `expr` is null.

**Acceptance criteria:**
- `generate aconfig --config CONF-UAV-BUILD-001 --print-request` in `examples/generators/aconfig` lists three guards: the `requires` and `excludes` rules and `PC-UAV-GEOFENCE-RATE`; at `CONF-UAV-DEPLOY-001` it lists `PC-UAV-GEOFENCE-RATE` only, with `items` containing both `Features::Telemetry.rateHz` and `Features::Geofence`.
- Two runs give byte-identical `guards[]`.
- With `--stage runtime`, the 3 guards of `CONF-UAV-BUILD-001` each have `checkAt` equal to `[runtime]`.
- The `contractHash` of `model/` is the same before and after the change.
