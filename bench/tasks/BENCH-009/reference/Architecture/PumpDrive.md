---
type: PartDef
name: PumpDrive
status: draft
features:
  - name: cmdIn
    type: Port
    typedBy: Interfaces::FlowCmdPort
  - name: maxRate
    typedBy: ScalarValues::Real
    value: 999
    unit: mL/h
---

Peristaltic drive mechanism.
