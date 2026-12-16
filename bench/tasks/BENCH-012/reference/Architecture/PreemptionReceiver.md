---
type: PartDef
name: PreemptionReceiver
status: draft
features:
  - name: preemptOut
    type: Port
    typedBy: Interfaces::PreemptPort
  - name: range
    type: ScalarValues::Real
    value: 500
    unit: m
satisfies:
  - REQ-ISC-003
---

Receiver for emergency-vehicle emitters.
