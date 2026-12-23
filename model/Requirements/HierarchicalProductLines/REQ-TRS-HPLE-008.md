---
type: Requirement
id: REQ-TRS-HPLE-008
name: "A driving parameter names the parameters it drives with drives:, and the upward bindTo: is deprecated"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-HPLE-000]
breakdownAdr: ADR-SYS-HPLE-002
tags:
  - variability
  - feature-model
---

A `FeatureDef` parameter entry shall accept `drives:`, a string or a list of strings, each a
canonical dotted parameter reference `<FeatureDef>.<param>` whose `FeatureDef` is written as a
qualified name or a `FEAT-*` id. In a `Configuration`, each parameter named by `drives:` (the
driven parameter) shall take the value of the parameter that declares it (the driver) exactly
where a `bindTo:` naming the driver would give it today: after the driven parameter's own or
inherited binding and its fixed `value:`, and before its `default:`. The tool shall apply `E202`
to the driven value against the driven parameter's `range:`, shall apply `E229` with the driven
parameter as the dependent, and shall report the source of the driven value as
`drives <driver>` in the provenance of `show` and `configure`.

The tool shall report:

1. `E256` for a `drives:` value that is not a string or a list of strings, an entry that is not in
   the dotted form, or an entry that names no declared parameter of a `FeatureDef` of the same
   model; when the entry names a parameter reachable only through `subConfigurations:`, the
   message shall name `parameterBindings:`;
2. `E257` for a driven parameter that has more than one distinct driver, counting `drives:` and
   `bindTo:` together, for a driven parameter that is fixed (`isFixed: true` or `value:`) or
   derived (`derivedFrom:`), for a parameter that drives itself, and for a cycle of `drives:`
   edges, naming every parameter on the cycle;
3. `W256` for a `bindTo:` on a parameter entry, with a message that gives the equivalent
   `drives:` entry and names the parameter that would carry it. The `bindTo:` shall keep its current
   effect.

A `bindTo:` and a `drives:` that state the same edge shall count as one driver.

## Rationale

`ADR-SYS-HPLE-002` makes every variability link point from the user to the used. `bindTo:` is
written on the component parameter and names the system parameter, so a component package cannot
be reused under another system package without editing it. `drives:` states the same edge from the
system side. `bindTo:` stays in effect, with a warning, so that existing models keep their values
while they migrate.

## Acceptance criteria

- A model in which `Long.packCapacityKwh` declares `drives: [Features::Battery::Pack.capacityKwh]`
  and a `Configuration` binds `Long.packCapacityKwh` to 100 gives `Pack.capacityKwh` the value
  100, with provenance `drives Features::Vehicle::Long.packCapacityKwh`; the same model written
  with `bindTo:` on `Pack.capacityKwh` gives the same value and one `W256` naming `drives:`.
- A driven value outside the driven parameter's `range:` reports `E202`.
- A driven parameter whose window closes before the driver's opens reports `E229`.
- A `drives:` entry naming an undeclared parameter reports `E256`.
- Two drivers of one parameter, a driven parameter with `value:`, and two parameters that drive
  each other each report `E257`.
- A parameter with `bindTo: S.p` whose driver `S.p` also declares `drives:` naming it reports
  `W256` and no `E257`.
