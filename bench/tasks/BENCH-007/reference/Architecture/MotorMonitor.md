---
type: PartDef
name: MotorMonitor
status: draft
features:
  - name: vib
    type: Part
    typedBy: Architecture::VibrationSensor
  - name: temp
    type: Part
    typedBy: Architecture::TemperatureSensor
  - name: diag
    type: Part
    typedBy: Architecture::DiagnosticUnit
connections:
  - from: vib.vibOut
    to: diag.vibIn
  - from: temp.tempOut
    to: diag.tempIn
---

Condition monitor of one motor.
