---
type: Requirement
id: REQ-TRS-BT-049
name: "show, feature and the generator request report a realisation's stage and what it consumes"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-BT-003
tags:
  - variability
  - binding-time
---

Syscribe shall report each consumer's mechanism stage and the items it consumes in `show`, `feature` and the generator request, with additive output only (`ADR-SYS-BT-003` decision 8 and question 4).

1. {#show} **`show`.** `show <Elem>` prints the effective `realisedAt:` (marked `derived` for a build variable's `FeatureDef`) and each consumed item with its window; with `--config`, an item that is `E766` in that Configuration is marked `late`. `--json` carries an optional `realisation` object `{stage, derived, consumes: [{item, kind, window, via, decidedAt, late}]}`, with `decidedAt` and `late` only under `--config`.
2. {#feature} **`feature <F>`.** Each consumer of the feature or of one of its parameters is listed with its stage in brackets.
3. {#contract} **Contract.** Each `parameters[]` and `features[]` item of the generator request that has a window carries an optional `latestAccepted`: the earliest mechanism stage among the consumers present in the Configuration at its stage, omitted when no consumer states one.
4. {#unchanged} **Unchanged output.** For a model with no `realisedAt:` and no windowed build variable, `show`, `feature` and the generator request's `contractHash` are identical to the output before this change.

**Acceptance criteria:**
- `show` of a `PartDef` with `realisedAt: compile` reading `{{Features::Propulsion.motorKV}}` lists `motorKV [compile..load]`; with `--config CONF-UAV-DEPLOY-001` it marks it `late` when the binding is made at `load`.
- `generate --print-request --config CONF-UAV-DEPLOY-001` of that model carries `latestAccepted: compile` on `motorKV`.
- The generator request of `examples/generators/aconfig` has the same `contractHash` as before.
