---
type: PartDef
name: ReactionWheel
status: draft
supertype: Architecture::Subsystem
features:
  - name: maxTorque
    typedBy: ScalarValues::Real
    value: 0.002
    unit: N*m
  - name: powerIn
    type: Port
    typedBy: Interfaces::PowerBusPort
  - name: dataIn
    type: Port
    typedBy: Interfaces::DataBusPort
---

Attitude reaction wheel.
