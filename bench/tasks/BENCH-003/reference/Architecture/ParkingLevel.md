---
type: PartDef
name: ParkingLevel
status: draft
features:
  - name: capacity
    typedBy: ScalarValues::Integer
    value: 120
  - name: sensor
    type: Part
    typedBy: Architecture::BaySensor
  - name: display
    type: Part
    typedBy: Architecture::GuidanceDisplay
connections:
  - from: sensor.status
    to: display.feed
---

One level of the car park.
