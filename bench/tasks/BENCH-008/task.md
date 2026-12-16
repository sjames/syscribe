---
id: BENCH-008
domain: Vehicle Traffic
difficulty: 4
constructs: [PortDef, PartDef, StateDef, ItemDef, Requirement, TestCase]
---

A car maker is adding adaptive cruise control (ACC) to a mid-size sedan.

Three port definitions carry the signals: `DistancePort` with an outgoing Real attribute
`distance`, `SpeedPort` with an outgoing Real attribute `speed`, and `ThrottleCmdPort` with an
outgoing Real attribute `throttle`.

A `RadarSensor` part definition has a Real attribute `maxRange` of 200 m and a port `rangeOut`
typed by `DistancePort`. A `WheelSpeedSensor` part definition has a port `speedOut` typed by
`SpeedPort`. A `ThrottleActuator` part definition has a port `cmdIn` typed by `ThrottleCmdPort`.

The `AccController` part definition has the ports `rangeIn` (typed by `DistancePort`), `speedIn`
(typed by `SpeedPort`) and `throttleOut` (typed by `ThrottleCmdPort`), a Real attribute `timeGap`
of 1.8 s and a Real attribute `maxSetSpeed` of 160 km/h. It exhibits the `AccModes` state machine.

The `AccSystem` part definition is made of the parts `radar` (`RadarSensor`), `wheelSensor`
(`WheelSpeedSensor`), `controller` (`AccController`) and `actuator` (`ThrottleActuator`). It
connects `radar.rangeOut` to `controller.rangeIn`, `wheelSensor.speedOut` to
`controller.speedIn`, and `controller.throttleOut` to `actuator.cmdIn`.

The `AccModes` state definition has the states `Off` (initial), `Standby` and `Active`. It moves
from `Off` to `Standby` on a `PowerOn` signal, from `Standby` to `Active` on an `Engage` signal,
and from `Active` back to `Standby` on a `Cancel` signal. `PowerOn`, `Engage` and `Cancel` are
item definitions.

Requirements: `REQ-ACC-001` ("Time gap"), in active mode the vehicle shall keep a time gap of
1.8 s to the vehicle ahead, satisfied by `AccController`; `REQ-ACC-002` ("Detection range"), the
system shall detect vehicles up to 200 m ahead, satisfied by `RadarSensor`. Test case
`TC-ACC-001` ("Hold time gap", L3) verifies `REQ-ACC-001`, and `TC-ACC-002` ("Detect at 200 m",
L2) verifies `REQ-ACC-002`.
