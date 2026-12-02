---
type: PartDef
name: HomeHub
domain: system
features:
  - name: command
    kind: port
  - name: sensing
    kind: part
    typedBy: Sensing::SensorUnit
connections:
  - from: command
    to: sensing.command
  - from: command
    to: sensing.status
---
The hub product; `sensing.status` is inherited from the peer SensorBase.
