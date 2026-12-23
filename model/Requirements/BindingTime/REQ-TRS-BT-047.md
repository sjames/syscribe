---
type: Requirement
id: REQ-TRS-BT-047
name: "A consumer whose stage is earlier than the window of an item it consumes is E765; a window that reaches past it is W758"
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

Syscribe shall report, from the declarations alone and only where both the consumer and the item state a stage, a consumer that cannot accept a decision the product line allows (`ADR-SYS-BT-003` decision 5 and question 1).

1. {#e765} **`E765`.** The consumer's mechanism stage is earlier than the earliest stage of the window of a feature or parameter it consumes ([[REQ-TRS-BT-046]]). Reported on the consumer's file, on the `FeatureDef` for a `buildExports:` or a parameter's `buildVar:`, or on the `CalculationDef` for its `buildVar:`; the message names the mechanism (`realisedAt:`, `buildExports:` or `buildVar:`), the item, its window and the stage. `realisedAt: runtime` is never reported.
2. {#gates} **Gates.** For a gate, only a feature in a top-level conjunct of the effective gate, as a literal or negated, is checked; a feature reached only under `or` is not reported as `E765`.
3. {#w758} **`W758`.** The consumer's mechanism stage lies inside an item's window and is earlier than its latest stage. Not raised for a `draft` consumer; gate with `--deny W758`.
4. {#dormant} **Dormant.** An item without a window, and a consumer without a stage, raise neither code.

**Acceptance criteria:**
- `examples/single-file-feature-model` with `Wdt.timeoutMs` at `bindingTime: load` and `buildVar: WDT_TIMEOUT_MS` is `E765` on `Features/_index.md`; as shipped, with `bindingTime: compile`, it is clean.
- A `PartDef` with `realisedAt: compile` and `appliesWhen: Features::Telemetry` (`load..runtime`) is `E765`; with `appliesWhen: Features::Telemetry or Features::Propulsion` it is not.
- A `PartDef` with `realisedAt: compile` reading `{{Features::Propulsion.motorKV}}` (`compile..load`) is `W758`, and is silent while `draft`.
- `model/`, `model_gti/` and `model_auto/` report no `E765` and no `W758`.
