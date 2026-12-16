---
type: PartDef
name: PowerUnit
status: draft
supertype: Architecture::Subsystem
features:
  - name: solarIn
    type: Port
    typedBy: Interfaces::PowerBusPort
  - name: batteryIo
    type: Port
    typedBy: Interfaces::PowerBusPort
  - name: busOut
    type: Port
    typedBy: Interfaces::PowerBusPort
---

Power conditioning and distribution unit.
