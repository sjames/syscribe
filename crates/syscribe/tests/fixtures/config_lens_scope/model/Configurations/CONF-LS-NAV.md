---
type: Configuration
id: CONF-LS-NAV
name: "Approved, names Nav only, binds over the limit"
status: approved
featureModel: Features
features:
  Features::Nav: true
parameterBindings:
  Features::Brakes.maxBar: 999
---

E221: maxBar is over the limit of PC-MAXBAR.
