---
type: Configuration
id: CONF-UAV-FLIGHT-001
name: "UAV — flight settings"
status: draft
featureModel: Features
bindingStage: runtime
derivedFrom: CONF-UAV-DEPLOY-001
features:
  Features::Geofence: true
parameterBindings:
  Features::Telemetry.rateHz: 20
---

Run time: the values the running system starts with. Geofencing starts on and the
telemetry rate at 20 Hz; both stay open to the system.
