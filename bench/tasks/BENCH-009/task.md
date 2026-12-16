---
id: BENCH-009
domain: Medical Health
difficulty: 4
constructs: [PortDef, PartDef, StateDef, ItemDef, Requirement, ADR, TestCase]
---

A medical device company is designing a volumetric infusion pump for hospital wards.

Two port definitions: `FlowCmdPort`, with an outgoing Real attribute `rate`, and `PressurePort`,
with an outgoing Real attribute `linePressure`.

The `PumpDrive` part definition has a port `cmdIn` typed by `FlowCmdPort` and a Real attribute
`maxRate` of 999 mL/h. The `PressureSensor` part definition has a port `pressureOut` typed by
`PressurePort` and a Real attribute `occlusionLimit` of 100 kPa. The `DoseController` part
definition has a port `cmdOut` typed by `FlowCmdPort`, a port `pressureIn` typed by
`PressurePort`, and a Real attribute `rateAccuracy` of 5 %. It exhibits the `InfusionStates` state
machine. The `UserPanel` part definition has an Integer attribute `keyCount` of 12.

The `InfusionPump` part definition is made of the parts `drive` (`PumpDrive`), `sensor`
(`PressureSensor`), `controller` (`DoseController`) and `panel` (`UserPanel`), and has a Real
attribute `mass` of 2.1 kg. It connects `controller.cmdOut` to `drive.cmdIn` and
`sensor.pressureOut` to `controller.pressureIn`.

The `InfusionStates` state definition has the states `Idle` (initial), `Infusing`, `Paused` and
`Alarm`. `Idle` goes to `Infusing` on `StartInfusion`; `Infusing` goes to `Paused` on
`PauseRequest` and to `Alarm` on `OcclusionDetected`; `Paused` goes back to `Infusing` on
`StartInfusion`. `StartInfusion`, `PauseRequest` and `OcclusionDetected` are item definitions.

Top requirement `REQ-INF-001` ("Safe delivery"): the pump shall deliver the prescribed dose
safely. Under the accepted decision `ADR-INF-001` ("Pressure-based occlusion detection") it is
broken down into `REQ-INF-002` ("Occlusion detection"), the pump shall detect a downstream
occlusion within 30 s, and `REQ-INF-003` ("Rate accuracy"), the delivered rate shall be within
5 % of the set rate; both are derived from `REQ-INF-001`. `PressureSensor` satisfies
`REQ-INF-002` and `DoseController` satisfies `REQ-INF-003`. Test case `TC-INF-001` ("Occlusion
alarm", L2) verifies `REQ-INF-002`; `TC-INF-002` ("Gravimetric rate check", L2) verifies
`REQ-INF-003`.
