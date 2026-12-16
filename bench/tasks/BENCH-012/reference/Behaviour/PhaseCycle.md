---
type: StateDef
name: PhaseCycle
status: draft
subStates:
  - name: MainGreen
    isInitial: true
    transitions:
      - target: AllRed
        accept: Interfaces::PedCall
      - target: Preempted
        accept: Interfaces::PreemptRequest
  - name: AllRed
    transitions:
      - target: SideGreen
        accept: Interfaces::ClearanceElapsed
  - name: SideGreen
    transitions:
      - target: MainGreen
        accept: Interfaces::ClearanceElapsed
      - target: Preempted
        accept: Interfaces::PreemptRequest
  - name: Preempted
    transitions:
      - target: MainGreen
        accept: Interfaces::PreemptCleared
---

Phase sequence of the intersection.
