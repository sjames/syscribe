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
mount path. For each `Configuration` that selects the constrained feature, the tool shall report:

1. `E219` when a `requires:` target in a lower tier is selected by no `Configuration` in that
   `Configuration`'s consolidated subtree;
2. `E220` when an `excludes:` target in a lower tier is selected by at least one `Configuration` in
   that subtree;
3. `E212` when the target resolves neither locally nor in any loaded peer model.

Each `E219`/`E220` message shall name the lower-tier `Configuration`s judged and the repository
alias they were loaded from. A `Configuration` with no `subConfigurations:` shall count as
selecting no lower-tier `FeatureDef`. A lower tier's own validation shall report none of these
findings.

## Rationale

Spec §9.9 promised a check that the system selection is realised by the component selection; it
was never built, and its direction (the component names the system feature) contradicts
`REQ-TRS-HPLE-005`. Placing the constraint on the upper tier, which already names the lower tier
in `subConfigurations:`, gives the check without an upward reference, as Gears imported mixins and
pure::variants hierarchical variant composition do (`ADR-SYS-HPLE-002`).

## Acceptance criteria

- A vehicle model whose `Long` feature `requires:` the battery line's LFP feature, with a
  `Configuration` selecting `Long` and consolidating the NMC battery `Configuration`, reports
  exactly one `E219` on that `Configuration`, naming the NMC `Configuration`; consolidating the
  LFP battery `Configuration` reports none.
- The same model with `excludes:` in place of `requires:` reports `E220` for the LFP case and
  nothing for the NMC case.
- A `requires:` target that exists in no loaded model reports `E212`.
- Validating the battery model on its own reports none of these findings.
