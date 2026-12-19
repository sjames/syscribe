---
type: StateDef
name: GridMonitor
subStates:
  - name: Normal
    isInitial: true
    transitions:
      - {target: Tripped, accept: {payload: Sample, as: s}, guard: "s.v > {{Features::Grid.overVoltagePu}}"}
  - name: Tripped
---

Trips when the grid voltage (per unit) exceeds the profile's over-voltage limit, read from the feature
parameter.
