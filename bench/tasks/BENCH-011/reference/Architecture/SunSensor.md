---
type: PartDef
name: SunSensor
status: draft
supertype: Architecture::Subsystem
features:
  - name: fieldOfView
    typedBy: ScalarValues::Real
    value: 60
    unit: deg
  - name: dataOut
    type: Port
    typedBy: Interfaces::DataBusPort
---

Coarse sun sensor.
