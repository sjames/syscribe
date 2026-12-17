---
type: PartDef
name: Gateway
status: draft
features:
  - name: lan
    type: Port
    typedBy: Interfaces::EthernetPort
  - name: wan
    type: Port
    typedBy: Interfaces::CellularPort
  - name: maxThroughput
    typedBy: ScalarValues::Real
    value: 100
    unit: Mbit/s
satisfies:
  - REQ-NET-001
---

Cellular gateway.
