---
type: FeatureDef
id: FEAT-UAV-PROP
name: Propulsion
mandatory: true
groupKind: mandatory
parameters:
  - name: motorKV
    type: ScalarValues::Real
    unit: rpm/V
    range: "900..1200"
    isRequired: true
    bindingTime: compile
---

Propulsion. The motor constant is fixed at build time, so it has no flag.
