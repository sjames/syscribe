---
type: Requirement
id: REQ-TRS-HPLE-007
name: "The retired two-level fields contributesTo and Configuration satisfies are reported with their replacement"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-HPLE-000]
breakdownAdr: ADR-SYS-HPLE-002
tags:
  - variability
  - schema
---

The tool shall report `W047` for a `contributesTo:` key on an element of any type, and for a
`satisfies:` key on a `Configuration`. Each message shall name the replacement: a `requires:`
entry on the upper `FeatureDef`, or a `subConfigurations:` entry on the upper `Configuration`.
Neither key shall create a link, a reverse-index entry or any other finding.

The validation codes `E210`, `E211`, `E214` and `W013` shall not be emitted, and shall be listed
in the validation-code catalogues as retired and never emitted, so that their numbers are not
reused.

A `Configuration` shall still require `featureModel:` (`E201`), and its value shall not restrict
which `FeatureDef`s the validity checks judge.

## Rationale

`ADR-SYS-HPLE-002` retires spec §9.9. Both keys were accepted and ignored, so a model using them
validated clean while its author believed a check was in place. Both point from a lower level to
an upper one, which the ADR's governing principle forbids. A warning that names the replacement
lets an author or an agent migrate the model, following the precedent of `defaultValue:`
(`ADR-SYS-CFGVAL-002`). Keeping the retired codes catalogued stops a later feature from giving an
old number a new meaning.

## Acceptance criteria

- A `FeatureDef` with `contributesTo:` reports one `W047` whose message contains `requires:`.
- A `Configuration` with `satisfies:` reports one `W047` whose message contains
  `subConfigurations:`, and `links` on it lists no `satisfies` relationship.
- A `Part` with `satisfies:` naming a `Requirement` reports no `W047`.
- No finding with code `E210`, `E211`, `E214` or `W013` is produced for any example model, and
  `explain` on each of these codes states that it is retired.
- A `Configuration` without `featureModel:` reports `E201`.
