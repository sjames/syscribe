---
type: Requirement
id: REQ-TRS-KNOCKOUT-007
name: "A knockout screen runs on a Configuration, on the base model or over every Configuration, the worst grade winning"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-KNOCKOUT-001]
breakdownAdr: ADR-SYS-KNOCKOUT-001
tags:
  - verification
  - value-references
  - variability
---

The knockout screen shall honour the product-line lens (`ADR-SYS-KNOCKOUT-001` rule 9).

## Behavior

- {#config} **`--config C`.** The screen runs on `project(model, C)` with placeholders substituted. A holder gated out of C is `not-screened: inactive in C`. A feature parameter's probe replaces C's binding, and the parameter's `range:` bounds the ladder.
- {#base} **Base model.** Without `--config` the base (150 %) model is screened: design values with every detector; feature parameters at their fixed values or defaults with D1 and D2 only.
- {#all-configs} **`--all-configs`.** Each Configuration is screened and a subject × Configuration grade matrix is printed; a subject's overall grade is its worst grade over the Configurations that contain it. A staged Configuration with open features (`REQ-TRS-BT-031`) is skipped and listed. The score is computed over the overall grades.
- {#tiers} **Tiers.** A feature parameter is screened in the Configuration whose (effective) `parameterBindings` bind it; a probe never loads or crosses into a peer repository.

## Documentation

`syscribe help knockout`, the knockout guide.
