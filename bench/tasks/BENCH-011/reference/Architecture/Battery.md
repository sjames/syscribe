---
type: PartDef
name: Battery
status: draft
supertype: Architecture::Subsystem
features:
  - name: capacity
    type: ScalarValues::Real
    value: 40
    unit: Wh
  - name: powerIo
    type: Port
    typedBy: Interfaces::PowerBusPort
satisfies:
  - REQ-SAT-003
---

Lithium-ion battery.
