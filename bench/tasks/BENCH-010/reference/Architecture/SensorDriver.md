---
type: PartDef
name: SensorDriver
status: draft
domain: software
features:
  - name: pollInterval
    typedBy: ScalarValues::Real
    value: 250
    unit: ms
allocatedTo: Architecture::Mcu
---

Driver for the temperature sensor.
