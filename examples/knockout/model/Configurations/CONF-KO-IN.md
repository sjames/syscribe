---
type: Configuration
id: CONF-KO-IN
name: "India product"
status: approved
featureModel: Features
features:
  Features::Grid: true
  Features::Mppt: true
parameterBindings:
  Features::Grid.overVoltagePu: 1.1
  Features::Grid.reconnectDelayS: 300
  Features::Grid.islandClearS: 2
  Features::Grid.nominalFrequencyHz: 50
  Features::Grid.maxPowerW: 5000
  Features::Mppt.scanPeriodS: 300
---

The India product. It binds a shorter scan period, which the MPPT machine never reads.
