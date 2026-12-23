---
type: FeatureModel
name: Features
featureTree:
  - name: Cell
    mandatory: true
    parameters:
      - name: siteCode
        type: String
        isRequired: true
      - name: capacityAh
        type: Real
        isRequired: true
      - name: maxVolt
        type: Real
        isRequired: true
      - name: cycleLife
        type: Integer
        isRequired: true
  - name: Cooling
    parameters:
      - name: flowRate
        type: Real
        isRequired: true
---

`Cell` is mandatory with four required parameters, declared out of alphabetical order; `Cooling`
is optional with one more.
