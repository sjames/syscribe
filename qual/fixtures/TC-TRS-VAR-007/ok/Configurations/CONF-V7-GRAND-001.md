---
type: Configuration
id: CONF-V7-GRAND-001
name: "Grandchild — inherits through two levels, overrides the timeout"
status: draft
featureModel: Features
derivedFrom: CONF-V7-CHILD-001
parameterBindings:
  Features::Wdt.timeoutMs: 250
overrides:
  - Features::Wdt.timeoutMs
---
CONF-V7-GRAND-001.
