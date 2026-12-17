---
type: Part
name: engine
redefines: VehicleMasses::car::engine
features:
  - name: mass
    typedBy: ISQ::MassValue
    value: 100
    unit: kg
    redefines: MassRollup::MassedThing::mass
---

The example car's engine.
