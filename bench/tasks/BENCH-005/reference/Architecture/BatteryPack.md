---
type: PartDef
name: BatteryPack
status: draft
features:
  - name: usableEnergy
    typedBy: ScalarValues::Real
    value: 20
    unit: kWh
  - name: modules
    type: Part
    typedBy: Architecture::BatteryModule
    multiplicity: '4'
---

The stationary battery pack.
