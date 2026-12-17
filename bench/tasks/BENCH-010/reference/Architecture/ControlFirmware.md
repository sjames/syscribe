---
type: PartDef
name: ControlFirmware
status: draft
domain: software
features:
  - name: setpointStep
    typedBy: ScalarValues::Real
    value: 0.5
    unit: degC
  - name: controlPeriod
    typedBy: ScalarValues::Real
    value: 1
    unit: s
allocatedTo: Architecture::Mcu
satisfies:
  - REQ-THERM-001
---

Temperature control loop.
