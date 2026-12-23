---
type: Requirement
id: REQ-TRS-KNOCKOUT-002
name: "A knockout subject is one numeric, boolean or enumeration value probed along a fixed deterministic ladder"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-KNOCKOUT-001]
breakdownAdr: ADR-SYS-KNOCKOUT-001
tags:
  - verification
  - value-references
---

The knockout screen shall take as subjects the scalar slots that can be written as `{{X.y}}`, and probe each one along a fixed ladder of values computed in decimal on the written text (`ADR-SYS-KNOCKOUT-001` rules 1–3, owner decisions 1, 8 and 9).

## Behavior

- {#design-values} **Design values.** Every attribute of `value_refs::attributes_of` (a `features:` entry's `value:` else `default:`, an `Attribute`/`AttributeDef` child, a tagged value `Stereotype.key`, a budget field of `FIELD_ATTRS`) whose holder is not a `FeatureDef` or `Configuration`. An attribute held by an `Attribute` child is screened once, under its owner (`Owner.attr`).
- {#feature-parameters} **Feature parameters.** `<Feature>.<param>`: under a Configuration its binding, else its fixed `value:`, else its `default:`; on the base model its fixed value, else its default. A parameter with `derivedFrom:`, or driven (`drives:`, `bindTo:`), is not a subject.
- {#kinds} **Kinds.** A plain number, optionally followed by a unit word, is numeric; `true`/`false` is boolean; a value of a parameter with `enumValues:`, or of a feature typed by an `EnumerationDef`, is an enumeration. Anything else (a string, an expression, a list) is `not-screened` with the reason; an attribute with no value is `not-screened: no value`.
- {#population} **Population.** With no argument the screen takes every subject of a non-draft holder (`--under <package>` restricts holders to a subtree). The score and `W333` count only values cited as `{{X.y}}` and feature parameters (owner decision 1); every other subject is reported but not counted.
- {#ladder} **Ladder.** For a numeric value `v` written with `d` decimals: *near* `v × 1.1` and `v × 0.9` rounded to `d + 1` places (to an integer for an integer-typed or integer-written value, and `v ± 1` when that rounding gives back `v`; for `v = 0`, ± one unit of the last written digit); *far* `v × 2` and `v × 0.5`, plus both bounds of a declared `range:`; *knockout* `0`, and `−v` unless the unit is affine (°C, °F) or a declared range is non-negative. A boolean has one near probe, its negation; an enumeration's near ring is every other literal (owner decision 9). A probe outside a declared range moves to the bound, or is dropped when the bound equals `v`; a probe equal to `v` or to an earlier probe is dropped. For an affine unit the near and far factors apply to the kelvin magnitude. The ring factors are fixed (owner decision 8): the same model gives the same probes on every run, with no seed.
- {#in-memory} **In memory.** A probe replaces the one scalar in a copy of the holder's frontmatter (for a feature parameter, the Configuration's `parameterBindings` entry, else the declaration's `value:`/`default:`), keeping its unit word. No model file, sidecar or index is written.

## Documentation

`syscribe help knockout`, the knockout guide (`docs/model-guide/knockout.md`), the CLI reference.
