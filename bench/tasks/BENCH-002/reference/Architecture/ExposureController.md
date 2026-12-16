---
type: PartDef
name: ExposureController
status: draft
features:
  - name: aperture
    type: ScalarValues::Real
    value: 2.8
  - name: shutterSpeed
    type: ScalarValues::Real
    value: 0.008
    unit: s
  - name: isoSetting
    type: ScalarValues::Integer
    value: 400
satisfies:
  - REQ-PHOTO-001
---

Holds the exposure triangle settings.
