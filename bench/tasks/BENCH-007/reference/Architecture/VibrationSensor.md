---
type: PartDef
name: VibrationSensor
status: draft
features:
  - name: sampleRate
    typedBy: ScalarValues::Real
    value: 10
    unit: kHz
  - name: vibOut
    type: Port
    typedBy: Interfaces::MeasurementPort
---

Accelerometer on the bearing housing.
