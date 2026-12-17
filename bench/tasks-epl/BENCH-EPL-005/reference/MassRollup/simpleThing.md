---
type: Part
name: simpleThing
typedBy: MassRollup::MassedThing
features:
  - name: totalMass
    typedBy: ISQ::MassValue
    value: mass
    redefines: MassRollup::MassedThing::totalMass
---

A thing whose total mass is its own mass.
