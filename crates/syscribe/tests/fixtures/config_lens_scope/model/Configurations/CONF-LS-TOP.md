---
type: Configuration
id: CONF-LS-TOP
name: "Approved, consolidates CONF-LS-GPSOFF"
status: approved
featureModel: Features
features:
  Features::Radio: true
subConfigurations:
  - CONF-LS-GPSOFF
parameterBindings:
  Features::Brakes.maxBar: 180
---

Valid on its own; consolidates the invalid CONF-LS-GPSOFF.
