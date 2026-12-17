---
type: Part
name: compositeThing
typedBy: MassRollup::MassedThing
features:
  - name: totalMass
    typedBy: ISQ::MassValue
    default: mass + sum(subcomponents.totalMass)
    redefines: MassRollup::MassedThing::totalMass
---

A thing whose total mass is its own mass plus that of its subcomponents.
