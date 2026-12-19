---
type: Requirement
id: REQ-TRS-GENVAR-002
name: "The generator request carries every feature, parameter and constraint of the Configuration, resolved"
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

When `generate` runs with a Configuration, the request shall contain a `variability` object holding the Configuration's whole resolved variability.

## Behavior

- **Header.** `configuration` (id), `stage`, `stages` (the effective stage vocabulary in order, each with its `binder`) and `contractHash`.
- **`features[]`.** One entry per `FeatureDef`: id, qualified name, name, description (the body), `extRef`, parent, `groupKind`, `mandatory`, `isAbstract`, `requires`, `excludes`, binding window, `state`, `open`, and the source and stage of the decision.
- **`parameters[]`.** One entry per declared parameter: the owning feature's id and qualified name, name, type, unit, range, `enumValues`, `default`, `fallback`, required, fixed, the `derivedFrom:` expression when derived, window, effective value, `open`, source, stage and `consumedBy`. A parameter with no value has `value: null`.
- **`constraints[]`.** One entry per `parameterConstraints:` entry: id, expression, `appliesWhen`, severity and state (`satisfied`, `violated` or `undetermined`), as `residual` reports it.
- **Nothing is filtered.** Compile-only items, items with no binding window and the parameters of a feature that is off are all sent; the generator selects.
- **Deterministic.** Entries are sorted by id, then parameter name; the same model gives a byte-identical object.
- **Additive.** `protocolVersion` stays 1 and no existing request key changes. Without a Configuration the key is absent.

## Acceptance

On `examples/staged-configuration` the object lists both features and all four parameters for each of the three Configurations, with values equal to those `show` prints. The AIDL reference generator's output is unchanged.
