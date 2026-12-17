---
type: PartDef
name: Mcu
status: draft
domain: hardware
features:
  - name: clockFrequency
    typedBy: ScalarValues::Real
    value: 64
    unit: MHz
  - name: flashSize
    typedBy: ScalarValues::Real
    value: 512
    unit: KiB
  - name: i2c
    type: Port
    typedBy: Interfaces::I2cPort
  - name: gpio
    type: Port
    typedBy: Interfaces::GpioPort
---

Microcontroller.
