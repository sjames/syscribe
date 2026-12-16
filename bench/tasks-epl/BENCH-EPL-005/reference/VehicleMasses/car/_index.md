---
type: Part
name: car
typedBy: VehicleMasses::CarPart
subsets:
  - MassRollup::compositeThing
features:
  - name: vin
    type: Attribute
    redefines: VehicleMasses::CarPart::serialNumber
---

A car as a composite thing.
