---
type: Requirement
id: REQ-TRS-USAGE-001
name: "A usage is checked against its definition and the features it redefines"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - format
  - data-types
---

A value, reference, multiplicity, variant choice or stereotype given by a usage shall be checked
against the definition that types the usage and against the feature it redefines or subsets,
without the usage restating that definition (GH #599, `ADR-SYS-USAGE-001`).

## Behavior

1. {#type} **Effective type.** A value is checked against its feature's effective type
   (`REQ-TRS-USAGE-002`).
2. {#values} **Values.** Enumeration values (`REQ-TRS-USAGE-003`), reference values
   (`REQ-TRS-USAGE-004`), the number of values (`REQ-TRS-USAGE-005`) and a range stated on the
   entry itself (`REQ-TRS-USAGE-006`) are checked.
3. {#structure} **Structure.** Variations and variant choices (`REQ-TRS-USAGE-007`) and
   stereotypes on features (`REQ-TRS-USAGE-008`) are checked. Completeness is opt-in
   (`REQ-TRS-USAGE-009`).
4. {#variants} **Variants.** Every check runs in the base model and, through the projection, under
   `--config` and `--all-configs`. A value bound to a feature parameter is checked per
   Configuration only. A value whose effective type differs between gated alternatives of the
   redefined feature is also checked per Configuration only.
5. {#origins} **Origins.** The value checks apply to elements of every origin: authored Markdown,
   stdio plugin, annotated source and `.sysml` submodel.
6. {#compat} **Compatibility.** No check except the opt-in completeness check raises a finding
   on `model/`, `model_gti`, `model_auto`, `model_mg`, `model_sil` or any `examples/` root as of
   ce2cf33d.
7. {#perf} **Performance.** The checks shall add no more than 5% to the wall time of `validate` on
   `model/` and on `model_gti`.

## Documentation

Spec §3.6.1, §6, §8.5, §9.1–9.4, §11.12, the validation catalogue, `syscribe explain` for each new
code, `syscribe help` for `features`, `isVariation` and `isComplete`, and the authoring prompt.
