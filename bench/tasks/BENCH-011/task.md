---
id: BENCH-011
domain: Aerospace
difficulty: 5
constructs: [PortDef, PartDef, StateDef, ItemDef, Requirement, ADR, TestCase]
---

A university team is building a 3U CubeSat for Earth observation. Model its power and attitude
subsystems.

Two port definitions: `PowerBusPort`, with a Real attribute `voltage`, and `DataBusPort`, with an
Integer attribute `address`.

An abstract `Subsystem` part definition has a Real attribute `mass`. Every part definition below
except `CubeSat` specializes `Subsystem`:

- `SolarArray`: a Real attribute `peakPower` of 20 W and a port `powerOut` typed by `PowerBusPort`.
- `Battery`: a Real attribute `capacity` of 40 Wh and a port `powerIo` typed by `PowerBusPort`.
- `PowerUnit` (the power conditioning and distribution unit): the ports `solarIn`, `batteryIo` and
  `busOut`, all typed by `PowerBusPort`.
- `FlightComputer`: a port `powerIn` typed by `PowerBusPort`, a port `dataBus` typed by
  `DataBusPort`, and a Real attribute `clockFrequency` of 400 MHz.
- `ReactionWheel`: a Real attribute `maxTorque` of 0.002 N*m, a port `powerIn` typed by
  `PowerBusPort` and a port `dataIn` typed by `DataBusPort`.
- `SunSensor`: a Real attribute `fieldOfView` of 60 deg and a port `dataOut` typed by
  `DataBusPort`.

The `CubeSat` part definition has a Real attribute `totalMass` of 4 kg and the parts `array`
(`SolarArray`), `battery` (`Battery`), `pcdu` (`PowerUnit`), `obc` (`FlightComputer`), `wheels`
(`ReactionWheel`, multiplicity 3) and `sunSensor` (`SunSensor`). Connect `array.powerOut` to
`pcdu.solarIn`, `pcdu.batteryIo` to `battery.powerIo`, `pcdu.busOut` to `obc.powerIn`,
`pcdu.busOut` to `wheels.powerIn`, `obc.dataBus` to `wheels.dataIn`, and `sunSensor.dataOut` to
`obc.dataBus`. The `CubeSat` exhibits the `SatelliteModes` state machine.

`SatelliteModes` has the states `Detumble` (initial), `Nominal` and `Safe`: `Detumble` to `Nominal`
on `DetumbleComplete`, `Nominal` to `Safe` on `LowBattery`, and `Safe` to `Nominal` on
`GroundResume`, each an item definition.

Top requirement `REQ-SAT-001` ("Power positive"): the satellite shall be power positive in every
mode. Under the accepted decision `ADR-SAT-001` ("Body-mounted array with 40 Wh battery") it is
broken down into `REQ-SAT-002` ("Array power"), the solar array shall deliver at least 20 W at
beginning of life, satisfied by `SolarArray`, and `REQ-SAT-003` ("Battery capacity"), the battery
shall store at least 40 Wh, satisfied by `Battery`; both derive from `REQ-SAT-001`. Test cases:
`TC-SAT-001` ("Array illumination test", L2) verifies `REQ-SAT-002`; `TC-SAT-002` ("Battery
capacity test", L2) verifies `REQ-SAT-003`; `TC-SAT-003` ("Orbit power balance", L4) verifies
`REQ-SAT-001`.
