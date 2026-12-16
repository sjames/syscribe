---
type: PartDef
name: RadarSensor
status: draft
features:
  - name: maxRange
    type: ScalarValues::Real
    value: 200
    unit: m
  - name: rangeOut
    type: Port
    typedBy: Interfaces::DistancePort
satisfies:
  - REQ-ACC-002
---

Front long-range radar.
