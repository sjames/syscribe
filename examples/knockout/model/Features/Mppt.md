---
id: FEAT-KO-MPPT
type: FeatureDef
name: Mppt
mandatory: true
parameters:
  - {name: scanPeriodS, type: ScalarValues::Integer, range: "60..=3600", default: 600}
---

Maximum power point tracking with a periodic global scan.
