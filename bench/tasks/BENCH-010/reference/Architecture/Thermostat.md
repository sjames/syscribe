---
type: PartDef
name: Thermostat
status: draft
domain: system
features:
  - name: mcu
    type: Part
    typedBy: Architecture::Mcu
  - name: sensor
    type: Part
    typedBy: Architecture::TempSensorChip
  - name: relay
    type: Part
    typedBy: Architecture::RelayDriver
connections:
  - from: mcu.i2c
    to: sensor.i2c
  - from: mcu.gpio
    to: relay.gpio
---

The thermostat hardware assembly.
