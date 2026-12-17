---
type: PartDef
name: BatteryModule
status: draft
features:
  - name: seriesCount
    typedBy: ScalarValues::Integer
    value: 16
  - name: cells
    type: Part
    typedBy: Architecture::LfpCell
    multiplicity: '16'
  - name: pad
    type: Part
    typedBy: Architecture::ThermalPad
satisfies:
  - REQ-BATT-002
---

A 16-cell series module.
