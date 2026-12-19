---
type: Requirement
id: REQ-TRS-GENVAR-005
name: "A parameter can be bound before its feature is decided"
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

A Configuration shall be able to bind a parameter of a feature that is still `undecided`, so that the binding time of a parameter is independent of the binding time of its feature.

## Behavior

- **Allowed.** Binding a parameter whose own window contains the Configuration's stage raises no `E203` when the owning feature is `undecided` (`REQ-TRS-GENVAR-003`).
- **Still refused.** `E203` stays for a feature that is `deselected`, including one with no binding window, and for every unstaged Configuration.
- **Checked as usual.** The value is checked against type, `range:`, `enumValues:` and any narrowing. It is inherited by later stages and closed by `E754` like any other binding.
- **Later deselection.** When a later Configuration deselects the feature, the inherited binding is dropped, as inheritance already does, and is no error.
- **Same rule everywhere.** `validate`, `feature-check`, `bind`, the language server and the MCP tools give the same answer, and so does a binding through `subConfigurations:`.

## Acceptance

With `Telemetry` bound only at `runtime`, a `load`-stage Configuration that does not name the feature can bind `Telemetry.mode`; the same binding with `Telemetry: false` is `E203`.
