---
type: Configuration
id: CONF-OV-BASE
name: "CONF-OV-BASE"
status: approved
featureModel: Features
features:
  Features::Nav::Map: true
  Features::Log: true
  Features::Wdt: true
parameterBindings:
  Features::Nav::Gps.rate: 10
  Features::Log.level: 2
  Features::Wdt.timeoutMs: 100
---

Fixture configuration.
