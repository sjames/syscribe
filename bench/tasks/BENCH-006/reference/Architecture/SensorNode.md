---
type: PartDef
name: SensorNode
status: draft
features:
  - name: eth
    type: Port
    typedBy: Interfaces::EthernetPort
  - name: reportInterval
    typedBy: ScalarValues::Real
    value: 5
    unit: s
satisfies:
  - REQ-NET-002
---

A wired field sensor node.
