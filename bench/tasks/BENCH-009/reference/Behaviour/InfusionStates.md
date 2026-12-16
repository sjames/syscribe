---
type: StateDef
name: InfusionStates
status: draft
subStates:
  - name: Idle
    isInitial: true
    transitions:
      - target: Infusing
        accept: Interfaces::StartInfusion
  - name: Infusing
    transitions:
      - target: Paused
        accept: Interfaces::PauseRequest
      - target: Alarm
        accept: Interfaces::OcclusionDetected
  - name: Paused
    transitions:
      - target: Infusing
        accept: Interfaces::StartInfusion
  - name: Alarm
---

Infusion states of the pump.
