---
type: Part
name: filteredMassThing
subsets:
  - MassRollup::compositeThing
features:
  - name: minMass
    type: ISQ::MassValue
    isAbstract: true
  - name: totalMass
    type: ISQ::MassValue
    value: mass + sum(subcomponents.totalMass.?{in p :> ISQ::mass; p > minMass})
    redefines: MassRollup::MassedThing::totalMass
---

A composite thing that counts only subcomponents heavier than minMass.
