---
type: PartDef
name: TempSensorChip
status: draft
domain: hardware
features:
  - name: resolution
    type: ScalarValues::Real
    value: 0.0625
    unit: degC
  - name: i2c
    type: Port
    typedBy: Interfaces::I2cPort
---

Digital temperature sensor.
