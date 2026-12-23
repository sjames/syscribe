---
type: Requirement
id: REQ-TRS-HPLE-006
name: "An upper-tier feature constraint may name a FeatureDef of a consolidated lower tier and is judged against the consolidated selections"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-HPLE-000]
breakdownAdr: ADR-SYS-HPLE-002
tags:
  - variability
  - multi-repo
---

A `FeatureDef`'s `requires:` and `excludes:` entries, and a `crossTreeConstraints:` entry, shall
accept a `FeatureDef` reachable through the `subConfigurations:` of the model's `Configuration`s
at any depth, written as its peer-native qualified name, its `FEAT-*` id or a `repoImports:`
mount path. For each `Configuration` that selects the constrained feature, the tool shall judge
the target against the effective selection, after `derivedFrom:` inheritance and `overrides:`, of
every `Configuration` in that `Configuration`'s consolidated subtree, and shall report:

1. `E219` when a `requires:` target in a lower tier is selected by no `Configuration` in the
   subtree;
2. `E220` when an `excludes:` target in a lower tier is selected by at least one `Configuration`
   in the subtree;
3. `E212` when the target resolves neither locally nor in any loaded peer model.

Each `E219`/`E220` message shall name the lower-tier `Configuration`s judged and the repository
alias each was loaded from. A `Configuration` with no `subConfigurations:` shall count as
selecting no lower-tier `FeatureDef`.

`feature-check --deep` shall add, for each `Configuration`, every lower-tier `FeatureDef` selected
by a `Configuration` of its consolidated subtree as a fixed true fact, and every other lower-tier
`FeatureDef` named by a cross-tier constraint as a fixed false fact, so that `E225` reports a
`Configuration` that violates a cross-tier constraint. The void, dead and false-optional analysis
(`E223`, `E224`, `W018`) shall cover only the features of the model being checked.

The validation of a lower-tier model on its own shall report none of these findings.

## Rationale

Spec §9.9 promised a check that the system selection is realised by the component selection; it
was never built, and its direction (the component names the system feature) contradicts the
principle of `ADR-SYS-HPLE-002` that a lower level is never aware of an upper level. Placing the
constraint on the upper tier, which already names the lower tier in `subConfigurations:`, gives
the check without an upward reference, as Gears imported mixins and pure::variants hierarchical
variant composition do. The lower variant is still picked by name (`REQ-TRS-HPLE-001`); this
requirement checks the pick, it does not make it.

## Acceptance criteria

- A vehicle model whose `Long` feature `requires:` the battery line's LFP feature, with a
  `Configuration` selecting `Long` and consolidating the NMC battery `Configuration`, reports
  exactly one `E219` on that `Configuration`, naming the NMC `Configuration` and its repository
  alias; consolidating the LFP battery `Configuration` reports none.
- The same model with `excludes:` in place of `requires:` reports `E220` for the LFP case and
  nothing for the NMC case.
- The same constraint written as a `crossTreeConstraints:` entry gives the same findings.
- A `Configuration` that consolidates both battery `Configuration`s reports no `E219` for the
  `requires:` case and one `E220` for the `excludes:` case.
- A `requires:` target that exists in no loaded model reports `E212`.
- `feature-check --deep` on the vehicle model reports `E225` for the `Configuration` that
  consolidates the NMC battery `Configuration`, and does not report `Long` as a dead feature.
- Validating the battery model on its own reports none of these findings.
