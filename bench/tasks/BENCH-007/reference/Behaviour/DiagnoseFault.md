---
type: ActionDef
name: DiagnoseFault
status: draft
parameters:
  - name: window
    typedBy: ScalarValues::Real
    direction: in
  - name: report
    typedBy: Interfaces::FaultReport
    direction: out
subActions:
  - name: acquire
  - name: analyse
  - name: classify
  - name: publish
successionConnections:
  - after: acquire
    before: analyse
  - after: analyse
    before: classify
  - after: classify
    before: publish
---

Diagnoses a bearing fault from one measurement window.
