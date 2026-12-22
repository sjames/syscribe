---
type: FeatureDef
id: FEAT-RADIO-001
name: Radio
groupKind: optional
parameters:
  - { name: channel, type: ScalarValues::Integer, range: "1..200", isRequired: true }
---

An optional radio; its channel is chosen per product.
