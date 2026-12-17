---
type: PartDef
name: TemperatureSensor
status: draft
features:
  - name: accuracy
    typedBy: ScalarValues::Real
    value: 0.5
    unit: degC
  - name: tempOut
    type: Port
    typedBy: Interfaces::MeasurementPort
---

Bearing temperature sensor.
