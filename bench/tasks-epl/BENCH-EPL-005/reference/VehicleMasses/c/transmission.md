---
type: Part
name: transmission
redefines: VehicleMasses::car::transmission
features:
  - name: mass
    typedBy: ISQ::MassValue
    value: 50
    unit: kg
    redefines: MassRollup::MassedThing::mass
---

The example car's transmission.
