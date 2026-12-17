---
type: PartDef
name: FlightComputer
status: draft
supertype: Architecture::Subsystem
features:
  - name: powerIn
    type: Port
    typedBy: Interfaces::PowerBusPort
  - name: dataBus
    type: Port
    typedBy: Interfaces::DataBusPort
  - name: clockFrequency
    typedBy: ScalarValues::Real
    value: 400
    unit: MHz
---

On-board computer.
