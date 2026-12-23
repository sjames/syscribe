---
type: Configuration
id: CONF-OV-DECL
name: "CONF-OV-DECL"
status: draft
featureModel: Features
derivedFrom: CONF-OV-BASE
features:
  FEAT-OV-LOG: false
parameterBindings:
  Features::Wdt.timeoutMs: 250
overrides:
  - Features::Log
  - FEAT-OV-WDT.timeoutMs
---

Fixture configuration.
