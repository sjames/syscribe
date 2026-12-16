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
    type: ScalarValues::Real
    value: 400
    unit: MHz
---

On-board computer.
