---
type: Requirement
id: REQ-TRS-HPLE-009
name: "A lower-tier package may declare exports:, and an upper tier may then name only what it exports"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-HPLE-000]
breakdownAdr: ADR-SYS-HPLE-002
tags:
  - variability
  - multi-repo
---

The `_index.md` of a `Package` or `LibraryPackage` shall accept `exports:`, a list of strings,
each either a `FeatureDef` reference (qualified name or `FEAT-*` id) or a dotted parameter
reference `<FeatureDef>.<param>`. An `exports:` shall govern the `FeatureDef`s in the subtree of
its package; where packages nest, the nearest enclosing package that declares `exports:` shall
govern. A `FeatureDef` entry shall export the selection of that feature, and a parameter entry
shall export that parameter; neither shall export the other.

In the repository that consolidates a lower tier through `subConfigurations:`, the tool shall
report `E524` when a `requires:` or `excludes:` entry, or a `crossTreeConstraints:` entry, names a
lower-tier `FeatureDef` that a governing `exports:` does not list, and when a `parameterBindings:`
key names a lower-tier parameter that a governing `exports:` does not list. The message shall list
the entries of the governing `exports:`.

In the model that declares it, the tool shall report:

1. `E525` for an `exports:` that is not a list of strings, an entry that is not a valid reference,
   an entry that resolves to no `FeatureDef` or declared parameter, and an entry that resolves
   outside the subtree of the declaring package;
2. `W048` for `exports:` on an element whose type is not `Package` or `LibraryPackage`, and the
   key shall be ignored.

A `FeatureDef` governed by no `exports:` shall be visible to every upper tier. References within
one model, `drives:` entries and `subConfigurations:` entries shall not be checked against
`exports:`.

## Rationale

A supplier's product line is consumed by integrators it does not know (`REQ-TRS-HPLE-005`). Once
an upper tier may constrain lower-tier features (`REQ-TRS-HPLE-006`), every feature of the lower
tier becomes something an integrator can depend on, and the supplier cannot tell which ones are
safe to rename or remove. An interface lets the supplier state what it supports, as FeatureIDE
feature-model interfaces do (Schröter et al., ICSE 2016), and still names nothing above the lower
tier. It is opt-in so that no existing lower tier has to change (`ADR-SYS-HPLE-002`).

## Acceptance criteria

- A battery model whose `Features` package exports `FEAT-PACK-LFP` and
  `Features::Pack.capacityKwh`, consolidated by a vehicle model whose `Long` feature
  `requires: [FEAT-PACK-LFP]` and whose `Configuration` binds `Features::Pack.capacityKwh`, reports
  no `E524`.
- The same vehicle model with `requires: [FEAT-PACK-NMC]`, which the battery model does not
  export, reports one `E524` whose message lists `FEAT-PACK-LFP` and
  `Features::Pack.capacityKwh`; a `parameterBindings:` key naming a non-exported parameter reports
  one `E524`.
- The same pair with no `exports:` in the battery model reports no `E524`.
- An `exports:` entry naming no element, and an entry naming a `FeatureDef` outside the declaring
  package, each report `E525` when the battery model is validated on its own.
- `exports:` on a `FeatureDef` reports `W048`.
