---
type: PartDef
name: Switch
status: draft
features:
  - name: uplink
    type: Port
    typedBy: Interfaces::EthernetPort
  - name: downlink
    type: Port
    typedBy: Interfaces::EthernetPort
  - name: portCount
    typedBy: ScalarValues::Integer
    value: 8
  - name: switchingCapacity
    typedBy: ScalarValues::Real
    value: 16
    unit: Gbit/s
---

Unmanaged industrial switch.
