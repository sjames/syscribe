---
type: PartDef
name: TrafficLight
status: draft
features:
  - name: cycleTime
    typedBy: ScalarValues::Real
    value: 90
    unit: s
  - name: cmdIn
    type: Port
    typedBy: Interfaces::ControlPort
  - name: heads
    type: Part
    typedBy: Architecture::LampHead
    multiplicity: '3'
satisfies:
  - REQ-TLIGHT-001
---

A pedestrian-crossing traffic light.
