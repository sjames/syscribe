---
type: PartDef
name: SignalHead
status: draft
isAbstract: true
features:
  - name: cmdIn
    type: Port
    typedBy: Interfaces::PhaseCmdPort
  - name: lampPower
    typedBy: ScalarValues::Real
    value: 12
    unit: W
---

A signal head.
