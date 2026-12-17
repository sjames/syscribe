---
type: PartDef
name: DiagnosticUnit
status: draft
features:
  - name: vibIn
    type: Port
    typedBy: Interfaces::MeasurementPort
  - name: tempIn
    type: Port
    typedBy: Interfaces::MeasurementPort
  - name: alarmThreshold
    typedBy: ScalarValues::Real
    value: 7.1
    unit: mm/s
satisfies:
  - REQ-DIAG-001
---

Evaluates the measurements.
