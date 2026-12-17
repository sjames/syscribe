---
type: Requirement
id: REQ-TRS-FMT-005
name: "type: in a features: entry names the usage kind only"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - schema
---

In a `features:` entry, `type:` shall name the usage kind of the entry: `Part`, `Port`,
`Attribute`, `Item`, `Action`, `State`, `ExhibitState`, `Connection`, `Interface`, `Flow`,
`Occurrence`, `EventOccurrence`, `Individual`, `Constraint`, `Calculation`, `Requirement`,
`Concern`, `Case`, `AnalysisCase`, `VerificationCase`, `UseCase`, `View`, `Rendering`,
`Metadata`, `Allocation`, `Succession`, `BindingConnector`, `Enumeration` or `Reference`. The
definition or scalar type that types the entry is written `typedBy:`.

A `type:` naming anything else (`type: ScalarValues::Real`, `type: ISQ::MassValue`,
`type: Battery`) shall be warning `W066`, which tells the author to write `typedBy:` instead. The
entry is still read as typed by that value. The repository's own models are written with
`typedBy:`.

## Rationale

`ADR-SYS-FMT-001` point 3 (GH #561), accepted by the owner in `PI-FMT-001#Q1` with no migrate
command. `type:` had two meanings in an entry; agents always used it for the kind and hand-written
references used it for the type in 45% of their entries, so every reader had to treat both forms
as one.
