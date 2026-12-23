---
type: Requirement
id: REQ-TRS-BT-048
name: "A staged Configuration that leaves an item undecided past the stage of a consumer is E766, and build-config follows the stage"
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

Syscribe shall report, for each staged `Configuration`, a present consumer that reads an item the Configuration's chain has not decided by the consumer's mechanism stage (`ADR-SYS-BT-003` decisions 6 and 9). `build-config` shall not write an open item as a decided value (decision 7).

1. {#e766} **`E766`.** In a staged `Configuration` at a stage no earlier than the consumer's stage `L`, the consumer's presence is not `absent`, and either a parameter it consumes was not decided by a Configuration of the chain at a stage no later than `L` (bound, fixed, derived from decided items or taken through `drives:`), or its gate is `undecided` when every feature not decided by stage `L` is unknown.
2. {#where} **Where.** Reported once per consumer and item, on the earliest Configuration of the `derivedFrom:` chain whose stage is no earlier than `L`, naming the consumer, the item and the stage that decided it or `open`. A pair that is `E765` is not also `E766`.
3. {#unstaged} **Unstaged.** An unstaged Configuration raises no `E766`.
4. {#nowaiver} **No waiver.** `overrides:` and `lintWaiver:` do not suppress `E766`.
5. {#buildconfig} **`build-config`.** `build-config --config C` exits 1 without output when `C` has an `E765` or `E766` on a build variable. For a Configuration earlier than the build stage, a variable whose item is open is listed on stderr and not emitted; `--allow-open` emits it with an `open` marker in each format that has comments. An undecided feature's `whenDeselected:` value is not emitted.

**Acceptance criteria:**
- In the scratch extension of `examples/staged-configuration` described in `ADR-SYS-BT-003`, `buildVar: MOTOR_KV` on `motorKV` (`compile..load`) is `E766` on `CONF-UAV-BUILD-001` (open at `compile`) and on no other Configuration; binding `motorKV` in `CONF-UAV-BUILD-001` clears it.
- In the same model `build-config --config CONF-UAV-BUILD-001` exits 1 and writes no variable.
- A `PartDef` with `realisedAt: load`, gated by `Telemetry` (`load..runtime`) and present in `CONF-UAV-DEPLOY-001`, which selects `Telemetry`, raises no `E766`; gated by a feature left undecided at `load`, it raises `E766` on `CONF-UAV-DEPLOY-001`.
- `examples/staged-configuration`, `examples/generators/aconfig` and `examples/ple-fixture` report no `E766`.
