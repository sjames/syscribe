---
type: FeatureModel
name: Features
featureTree:
  - name: Nav
    buildExports:
      - var: ENABLE_NAV
        whenSelected: 1
        whenDeselected: 0
parameterConstraints:
  - id: PC-UNKNOWN
    expression: "Features::Nav.missing <= 3"
    appliesWhen: Features::Nav
    severity: error
---

`PC-UNKNOWN` names a parameter that does not exist (`E213`).
