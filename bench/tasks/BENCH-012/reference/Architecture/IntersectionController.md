---
type: PartDef
name: IntersectionController
status: draft
features:
  - name: vehicleCmd
    type: Port
    typedBy: Interfaces::PhaseCmdPort
  - name: pedCmd
    type: Port
    typedBy: Interfaces::PhaseCmdPort
  - name: loopIn
    type: Port
    typedBy: Interfaces::DetectionPort
  - name: buttonIn
    type: Port
    typedBy: Interfaces::DetectionPort
  - name: preemptIn
    type: Port
    typedBy: Interfaces::PreemptPort
  - name: minGreen
    typedBy: ScalarValues::Real
    value: 7
    unit: s
  - name: allRed
    typedBy: ScalarValues::Real
    value: 2
    unit: s
  - name: pedClearance
    typedBy: ScalarValues::Real
    value: 12
    unit: s
exhibitsStates:
  - Behaviour::PhaseCycle
satisfies:
  - REQ-ISC-002
---

The signal controller.
