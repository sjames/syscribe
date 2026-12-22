---
type: Requirement
id: REQ-TRS-CFGVAL-000
name: "Every Configuration is checked against the constraints of its feature model by plain validate"
status: draft
reqDomain: software
reqClass: stakeholder
tags:
  - variability
  - feature-model
  - validation
---

`syscribe validate` shall report, for every `Configuration` of a model, each constraint of its
feature model that the Configuration's effective selection definitely violates — mandatory
membership, parent selection, `alternative`/`or` group cardinality, `requires:` and `excludes:` —
without requiring `feature-check --deep`.

## Rationale

ISO/IEC 26580:2021 3.6 defines a feature constraint as necessarily satisfied for all member
products, and 8.4.5.2 makes checking a bill-of-features against all constraints part of the
process. Today only `feature-check --deep` (`E225`) and `feature-check` (`E219`/`E220`) do it,
so `validate --all-configs` passes a product that is not a valid product of its line.
