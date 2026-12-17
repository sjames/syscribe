---
type: PartDef
name: BaySensor
status: draft
features:
  - name: detectionRange
    typedBy: ScalarValues::Real
    value: 2.5
    unit: m
  - name: status
    type: Port
    typedBy: Interfaces::OccupancyPort
satisfies:
  - REQ-PARK-001
---

Ultrasonic sensor above a bay.
