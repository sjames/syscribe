---
type: Part
name: c
subsets:
  - VehicleMasses::car
features:
  - name: mass
    typedBy: ISQ::MassValue
    value: 1000
    unit: kg
    redefines: MassRollup::MassedThing::mass
---

An example car; its total mass is 1150 kg.
