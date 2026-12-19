---
type: Configuration
id: CONF-UAV-DEPLOY-001
name: "UAV — deployment settings"
status: approved
featureModel: Features
bindingStage: load
derivedFrom: CONF-UAV-BUILD-001
features:
  Features::Telemetry: true
  Features::LegacyLink: false
parameterBindings:
  Features::Telemetry.encrypted: true
---

Deployment: fits telemetry, encrypted, and switches the legacy link off for good.
