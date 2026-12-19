---
type: Configuration
id: CONF-KO-US
name: "US product"
status: approved
featureModel: Features
features:
  Features::Grid: true
  Features::Mppt: true
parameterBindings:
  Features::Grid.overVoltagePu: 1.1
  Features::Grid.reconnectDelayS: 300
  Features::Grid.islandClearS: 2
  Features::Grid.nominalFrequencyHz: 60
  Features::Grid.maxPowerW: 5000
  Features::Mppt.scanPeriodS: 600
---

The US product.
