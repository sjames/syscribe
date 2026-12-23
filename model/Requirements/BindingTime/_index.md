---
type: Package
name: BindingTime
---

Requirements for binding time as a staged-configuration axis: an extensible stage vocabulary,
binding windows on features and parameters, stage-aware Configurations, residual variability,
a generated late-bound parameter file, provenance, projection, verification and UI.

All requirements derive from `REQ-TRS-BT-000` and are governed by `ADR-SYS-BT-001`
(`Decisions::BindingTimeADR`), or by the decision each one names in `breakdownAdr:` — for the
guards a generator emits for late-bound rules, `ADR-SYS-GEN-003` (`Decisions::RuntimeGuardsADR`).
Extends `REQ-TRS-PARAM-004`.
