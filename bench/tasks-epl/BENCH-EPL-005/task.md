---
id: BENCH-EPL-005
domain: Vehicle Traffic
difficulty: 5
constructs: [PartDef, Part]
source: "sysml/src/examples/Mass Roll-up Example/Vehicles.sysml"
---

Build a reusable mass roll-up pattern and apply it to a car, so that the total mass of any
assembly is computed from the masses of its components.

Package `MassRollup`. A `MassedThing` part definition has two attributes of type
`ISQ::MassValue`: `mass` (the thing's own mass) and `totalMass`. Three part usages, all typed by
`MassedThing`, give the patterns:

- `simpleThing` redefines `totalMass` as the expression `mass`.
- `compositeThing` has a part `subcomponents`, typed by `MassedThing` with multiplicity `*`, and
  redefines `totalMass` with the default expression `mass + sum(subcomponents.totalMass)`.
- `filteredMassThing` subsets `compositeThing`. It adds an abstract attribute `minMass` of type
  `ISQ::MassValue` and redefines `totalMass` as
  `mass + sum(subcomponents.totalMass.?{in p :> ISQ::mass; p > minMass})`, so only components
  heavier than `minMass` count.

Package `VehicleMasses`. A `CarPart` part definition specializes `MassedThing` and adds a String
attribute `serialNumber`. The part `car` is typed by `CarPart` and subsets `compositeThing`. In
`car`, the attribute `vin` redefines `serialNumber`; the part `carParts`, typed by `CarPart` with
multiplicity `*`, redefines `subcomponents`; and two parts, `engine` and `transmission`, each
subset both `simpleThing` and `carParts`.

As an example, the part `c` subsets `car` and redefines `mass` with the value 1000 kg. Inside `c`,
the part `engine` redefines the car's `engine` and sets its `mass` to 100 kg, and the part
`transmission` redefines the car's `transmission` and sets its `mass` to 50 kg, so that the total
mass of `c` comes to 1150 kg.
