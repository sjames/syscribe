---
type: FeatureDef
id: FEAT-UAV-TELEM
name: Telemetry
groupKind: optional
extRef: "b/310001"
bindingTime: load
latestBindingTime: runtime
parameters:
  - name: encrypted
    type: ScalarValues::Boolean
    default: true
    bindingTime: load
    latestBindingTime: runtime
  - name: rateHz
    type: ScalarValues::Real
    unit: Hz
    range: "1..50"
    default: 10
    bindingTime: runtime
---

Telemetry downlink, fitted at deployment.
