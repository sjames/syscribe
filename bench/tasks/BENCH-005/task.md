---
id: BENCH-005
domain: Energy Materials
difficulty: 3
constructs: [PartDef, Requirement, ADR, TestCase]
---

A storage integrator compares two lithium-ion cell chemistries for a stationary battery.

Start with an abstract `Cell` part definition with two Real attributes, `nominalVoltage` and
`capacity`, and no values. Two part definitions specialize `Cell`: `LfpCell`, a
lithium-iron-phosphate cell with `nominalVoltage` 3.2 V and `capacity` 100 Ah, and `NmcCell`, a
nickel-manganese-cobalt cell with `nominalVoltage` 3.7 V and `capacity` 60 Ah.

A `ThermalPad` part definition has a Real attribute `conductivity` of 3 W/(m*K).

A `BatteryModule` part definition has an Integer attribute `seriesCount` of 16, a part `cells`
typed by `LfpCell` with multiplicity 16, and a part `pad` typed by `ThermalPad`.

A `BatteryPack` part definition has a Real attribute `usableEnergy` of 20 kWh and a part `modules`
typed by `BatteryModule` with multiplicity 4.

The top requirement is `REQ-BATT-001` ("Pack energy"): the pack shall store at least 20 kWh of
usable energy. It is broken down, under the accepted decision `ADR-BATT-001` ("Use LFP cells in
16-cell modules"), into `REQ-BATT-002` ("Module voltage"): each module shall have a nominal voltage
of 51.2 V. `REQ-BATT-002` is derived from `REQ-BATT-001`. `BatteryModule` satisfies
`REQ-BATT-002`. Test case `TC-BATT-001` ("Module open-circuit voltage", L2) verifies
`REQ-BATT-002`.
