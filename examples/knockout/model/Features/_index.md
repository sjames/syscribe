---
type: Package
name: Features
parameterConstraints:
  - id: PC-KO-RECONNECT
    expression: "Features::Grid.reconnectDelayS >= 300"
    appliesWhen: Features::Grid
    severity: error
---

The feature model: the grid profile and the MPPT global scan.
