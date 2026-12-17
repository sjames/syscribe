---
type: PartDef
name: ExposureController
status: draft
features:
  - name: aperture
    typedBy: ScalarValues::Real
    value: 2.8
  - name: shutterSpeed
    typedBy: ScalarValues::Real
    value: 0.008
    unit: s
  - name: isoSetting
    typedBy: ScalarValues::Integer
    value: 400
satisfies:
  - REQ-PHOTO-001
---

Holds the exposure triangle settings.
