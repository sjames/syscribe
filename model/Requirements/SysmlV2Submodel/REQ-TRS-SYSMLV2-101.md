---
type: Requirement
id: REQ-TRS-SYSMLV2-101
name: "A SysML v2 usage written in the redefinition shorthand becomes an owned usage named after the feature it redefines"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-007]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - usage
---

A usage that declares no name of its own and redefines a feature shall be ingested as an owned
usage of its owner, named after the last segment of the first redefined feature, carrying
`redefines:` as `REQ-TRS-SYSMLV2-048` asks for named usages, and `value:`/`unit:` when it binds a
literal value. This holds for every spelling the SysML v2 examples use:

- the symbol form with a kind keyword: `attribute :>> mass = 1000 [kg];`, `part :>> engine;`,
  `port :>> p;`, `item :>> shape;` (an `Attribute`, `Part`, `Port`, `Item` respectively);
- the keyword form with a kind keyword: `part redefines engine { ... }` (its body is ingested
  under `<owner>::engine`);
- the keyword-less forms `:>> mass = 5;` and `redefines mass = 5000 [kg];`, which are
  `Attribute`s.

The keyword-less `redefines` form shall be read wherever the parser accepts the `:>>` spelling of
the same member: in a `part def`, `item def`, `attribute def`, `action def` or `state def` body,
where `sysml-v2-parser` 0.57.0 rejects the keyword and would otherwise skip the member with
`W541`.

A keyword-less usage with a name (`capacity : Real;`) in a `part def`, `part` or `item def` body is
an `Attribute` too. One with neither a name nor a redefinition has no identity and is counted in
`W543` as `reference usage`.

Found by the benchmark's SysML v2 control arm (GitHub #555, `PI-SYSMLV2-READ-001`).
