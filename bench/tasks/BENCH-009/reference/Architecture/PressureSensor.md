---
type: PartDef
name: PressureSensor
status: draft
features:
  - name: pressureOut
    type: Port
    typedBy: Interfaces::PressurePort
  - name: occlusionLimit
    typedBy: ScalarValues::Real
    value: 100
    unit: kPa
satisfies:
  - REQ-INF-002
---

Downstream pressure sensor.
