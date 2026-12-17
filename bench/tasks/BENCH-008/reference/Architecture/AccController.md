---
type: PartDef
name: AccController
status: draft
features:
  - name: rangeIn
    type: Port
    typedBy: Interfaces::DistancePort
  - name: speedIn
    type: Port
    typedBy: Interfaces::SpeedPort
  - name: throttleOut
    type: Port
    typedBy: Interfaces::ThrottleCmdPort
  - name: timeGap
    typedBy: ScalarValues::Real
    value: 1.8
    unit: s
  - name: maxSetSpeed
    typedBy: ScalarValues::Real
    value: 160
    unit: km/h
exhibitsStates:
  - Behaviour::AccModes
satisfies:
  - REQ-ACC-001
---

The ACC control unit.
