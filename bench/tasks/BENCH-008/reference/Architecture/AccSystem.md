---
type: PartDef
name: AccSystem
status: draft
features:
  - name: radar
    type: Part
    typedBy: Architecture::RadarSensor
  - name: wheelSensor
    type: Part
    typedBy: Architecture::WheelSpeedSensor
  - name: controller
    type: Part
    typedBy: Architecture::AccController
  - name: actuator
    type: Part
    typedBy: Architecture::ThrottleActuator
connections:
  - from: radar.rangeOut
    to: controller.rangeIn
  - from: wheelSensor.speedOut
    to: controller.speedIn
  - from: controller.throttleOut
    to: actuator.cmdIn
---

The adaptive cruise control system.
