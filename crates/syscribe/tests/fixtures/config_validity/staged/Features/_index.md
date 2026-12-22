---
type: FeatureModel
name: Features
featureTree:
  - name: Radio
    groupKind: alternative
    bindingTime: compile
  - name: Radio.Lora
    bindingTime: compile
    latestBindingTime: load
  - name: Radio.Wifi
    bindingTime: compile
    latestBindingTime: load
  - name: Logging
    bindingTime: load
    latestBindingTime: runtime
  - name: Telemetry
    bindingTime: load
crossTreeConstraints:
  - feature: Telemetry
    requires: [Logging]
---

The radio is chosen at compile time and its kind at load time; logging may be switched on by the
running system.
