---
type: PartDef
name: RelayDriver
status: draft
domain: hardware
features:
  - name: switchingCurrent
    typedBy: ScalarValues::Real
    value: 3
    unit: A
  - name: gpio
    type: Port
    typedBy: Interfaces::GpioPort
satisfies:
  - REQ-THERM-002
---

Heater relay and driver.
