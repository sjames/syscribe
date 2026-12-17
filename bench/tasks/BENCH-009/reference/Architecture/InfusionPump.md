---
type: PartDef
name: InfusionPump
status: draft
features:
  - name: drive
    type: Part
    typedBy: Architecture::PumpDrive
  - name: sensor
    type: Part
    typedBy: Architecture::PressureSensor
  - name: controller
    type: Part
    typedBy: Architecture::DoseController
  - name: panel
    type: Part
    typedBy: Architecture::UserPanel
  - name: mass
    typedBy: ScalarValues::Real
    value: 2.1
    unit: kg
connections:
  - from: controller.cmdOut
    to: drive.cmdIn
  - from: sensor.pressureOut
    to: controller.pressureIn
---

The volumetric infusion pump.
