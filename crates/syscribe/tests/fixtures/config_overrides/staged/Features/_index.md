---
type: FeatureModel
name: Features
featureTree:
  - name: Motor
    id: FEAT-OVS-MOTOR
    parameters:
      - name: kv
        type: Real
        range: "900..1200"
        bindingTime: compile
        latestBindingTime: load
---

`Motor` is optional, with a parameter bindable from compile to load time.
