---
type: Configuration
id: CONF-UAV-BUILD-001
name: "UAV — build settings"
status: approved
featureModel: Features
bindingStage: compile
features:
  Features::Propulsion: true
  Features::Camera: true
parameterBindings:
  Features::Propulsion.motorKV: 1000
---

Build time: the propulsion family, the motor constant and the camera.
