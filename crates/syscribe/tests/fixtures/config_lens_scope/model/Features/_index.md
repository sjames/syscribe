---
type: FeatureModel
name: Features
featureTree:
  - name: Brakes
    mandatory: true
    buildExports:
      - var: ENABLE_BRAKES
        whenSelected: 1
        whenDeselected: 0
    parameters:
      - name: maxBar
        type: Real
        isRequired: true
  - name: Nav
    buildExports:
      - var: ENABLE_NAV
        whenSelected: 1
        whenDeselected: 0
  - name: Nav.Gps
    mandatory: true
  - name: Radio
parameterConstraints:
  - id: PC-MAXBAR
    expression: "Features::Brakes.maxBar <= 300"
    appliesWhen: Features::Brakes
    severity: error
---

`Brakes` is mandatory with a required parameter limited to 300; `Nav` is optional with a
mandatory member `Gps`; `Radio` is optional.
