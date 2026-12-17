---
type: PartDef
name: DoseController
status: draft
features:
  - name: cmdOut
    type: Port
    typedBy: Interfaces::FlowCmdPort
  - name: pressureIn
    type: Port
    typedBy: Interfaces::PressurePort
  - name: rateAccuracy
    typedBy: ScalarValues::Real
    value: 5
    unit: '%'
exhibitsStates:
  - Behaviour::InfusionStates
satisfies:
  - REQ-INF-003
---

Closed-loop dose control.
