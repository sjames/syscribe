---
type: Configuration
id: CONF-LS-GPSOFF
name: "Approved, deselects the mandatory Gps"
status: approved
featureModel: Features
features:
  Features::Nav: true
  Features::Nav::Gps: false
parameterBindings:
  Features::Brakes.maxBar: 180
---

E216: Gps is mandatory under the selected Nav.
