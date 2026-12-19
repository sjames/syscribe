---
type: Package
name: Features
parameterConstraints:
  - id: PC-UAV-GEOFENCE-RATE
    expression: "Features::Telemetry.rateHz >= 5"
    appliesWhen: Features::Geofence
    severity: error
---

The UAV feature model. Each feature and parameter says at which stage it is bound.
