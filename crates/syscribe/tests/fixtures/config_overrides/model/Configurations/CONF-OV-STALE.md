---
type: Configuration
id: CONF-OV-STALE
name: "CONF-OV-STALE"
status: draft
featureModel: Features
derivedFrom: CONF-OV-BASE
features:
  Features::Nav: true
parameterBindings:
  Features::Wdt.timeoutMs: 100
overrides:
  - Features::Log
  - Features::Wdt.timeoutMs
  - Features::Nav
---

Fixture configuration.
