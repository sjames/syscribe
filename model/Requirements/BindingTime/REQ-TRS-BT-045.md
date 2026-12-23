---
type: Requirement
id: REQ-TRS-BT-045
name: "A design element states the latest stage its realisation accepts a variability decision with realisedAt:"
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

Syscribe shall accept an optional `realisedAt:` field, one stage name of the effective binding-time vocabulary, on a SysML definition or usage element, stating the latest stage at which the element and the artefacts its `implementedBy:` names can accept a variability decision they consume (`ADR-SYS-BT-003` decisions 1 and 2).

1. {#vocab} **Vocabulary.** A value that is not a stage of the effective vocabulary (`compile`, `load`, `runtime` and the stages declared in `[bindingTimes]`) is `E230`, and the element is then treated as stating no stage.
2. {#absent} **Absent.** An element with no effective stage (item 4) is exempt from `E765`, `E766` and `W758`. `realisedAt: runtime` raises none of them either.
3. {#types} **Types.** `realisedAt:` on a native process type (`Requirement`, `TestCase`, `TestPlan`, `ADR`, `PlanningItem` and the others), on a requirement, concern, viewpoint, view, metadata or rendering definition or usage, on a `Configuration`, a `FeatureDef` or a package, or inside a `features:` entry, is `W047`, and the message names the design element as the place for it.
4. {#effective} **Effective stage.** The stage of an element is its own `realisedAt:`, else that of the definition it is `typedBy:`, else that of the nearest element of its `supertype:` chain that states one (`ADR-SYS-BT-003` question 3, recommended option).
5. {#nowindow} **No window.** `realisedAt:` decides no feature and no parameter: projection, `params export` and the resolved contract's `open` flags are the same with and without it.

**Acceptance criteria:**
- A `PartDef` with `realisedAt: load` validates clean in a model with the default vocabulary; `realisedAt: flash` is `E230` naming the field and the stages.
- With `[bindingTimes.flash]` declared after `compile`, `realisedAt: flash` is accepted.
- `realisedAt:` on a `Requirement` and inside a `features:` entry are each `W047`.
- A `Part` typed by a `PartDef` with `realisedAt: compile` and no `realisedAt:` of its own has the effective stage `compile`.
- `params export` of `examples/staged-configuration` is byte-identical after a `realisedAt:` is added to an element.
