---
type: FeatureModel
name: Features
featureTree:
  - name: Brakes
    mandatory: true
    parameters:
      - name: maxBar
        type: Real
        isRequired: true
  - name: Nav
    bindingTime: compile
    latestBindingTime: load
  - name: Nav.Gps
    mandatory: true
  - name: Nav.Map
  - name: Radio
---

`Nav` is decided between compile and load time; its mandatory member `Gps` follows it.
