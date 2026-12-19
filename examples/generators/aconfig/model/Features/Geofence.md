---
type: FeatureDef
id: FEAT-UAV-GEOFENCE
name: Geofence
groupKind: optional
extRef: "b/310002"
requires: [Features::Telemetry]
bindingTime: load
latestBindingTime: runtime
parameters:
  - name: strictMode
    type: ScalarValues::Boolean
    default: false
    bindingTime: runtime
---

Geofencing. Flight operations switch it on; the running system may switch it off.
