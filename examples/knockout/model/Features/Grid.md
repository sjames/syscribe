---
id: FEAT-KO-GRID
type: FeatureDef
name: Grid
mandatory: true
parameters:
  - {name: overVoltagePu, type: ScalarValues::Real, range: "1.0..1.3", default: 1.1}
  - {name: reconnectDelayS, type: ScalarValues::Integer, range: "0..=900", default: 300}
  - {name: islandClearS, type: ScalarValues::Integer, range: "1..=5", default: 2}
  - {name: nominalFrequencyHz, type: ScalarValues::Integer, range: "50..=60", default: 60}
  - {name: maxPowerW, type: ScalarValues::Integer, range: "1000..=10000", default: 5000, buildVar: MAX_POWER_W}
---

The grid profile of a region: trip and reconnection limits, the nominal frequency and the power rating.
