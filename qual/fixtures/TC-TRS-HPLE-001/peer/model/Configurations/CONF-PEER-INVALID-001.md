---
type: Configuration
id: CONF-PEER-INVALID-001
name: "Invalid peer configuration"
status: approved
featureModel: Features
features:
  Features: true
  Features::Child: false
---
Selects the mandatory Root and explicitly deselects its mandatory Child — invalid on its own terms
(E216; an unnamed mandatory member would be implied, ADR-SYS-CFGVAL-002). Named by
`TC-TRS-HPLE-001`'s `e518/` fixture to prove a consolidator correctly refuses it.
