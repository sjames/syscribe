---
type: PartDef
name: HomeHub
domain: software
features:
  - name: command
    kind: port
  - name: sensing
    kind: part
    typedBy: Sensing::SensorUnit
connections:
  - from: command
    to: sensing.nosuchport
  - from: command
    to: nosuchpart.command
satisfies: [REQ-SEN-001, REQ-SEN-PARENT-001]
supertype: Sensing::Board
---
Wrong: a missing peer port (W056), a missing local part (E127), a hardware requirement on a
software part (E313), a parent requirement (E312), a hardware supertype (E315).
