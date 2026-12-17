---
type: PartDef
name: SolarArray
status: draft
supertype: Architecture::Subsystem
features:
  - name: peakPower
    typedBy: ScalarValues::Real
    value: 20
    unit: W
  - name: powerOut
    type: Port
    typedBy: Interfaces::PowerBusPort
satisfies:
  - REQ-SAT-002
---

Body-mounted solar array.
