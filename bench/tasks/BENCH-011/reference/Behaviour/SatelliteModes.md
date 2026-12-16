---
type: StateDef
name: SatelliteModes
status: draft
subStates:
  - name: Detumble
    isInitial: true
    transitions:
      - target: Nominal
        accept: Interfaces::DetumbleComplete
  - name: Nominal
    transitions:
      - target: Safe
        accept: Interfaces::LowBattery
  - name: Safe
    transitions:
      - target: Nominal
        accept: Interfaces::GroundResume
---

Operating modes of the satellite.
