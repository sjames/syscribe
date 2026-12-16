---
type: StateDef
name: AccModes
status: draft
subStates:
  - name: 'Off'
    isInitial: true
    transitions:
      - target: Standby
        accept: Interfaces::PowerOn
  - name: Standby
    transitions:
      - target: Active
        accept: Interfaces::Engage
  - name: Active
    transitions:
      - target: Standby
        accept: Interfaces::Cancel
---

Operating modes of the ACC.
