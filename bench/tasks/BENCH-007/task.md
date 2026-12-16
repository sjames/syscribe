---
id: BENCH-007
domain: Fault Diagnosis
difficulty: 3
constructs: [PortDef, PartDef, ItemDef, ActionDef, Requirement, TestCase]
---

A plant operator wants early warning of bearing faults on its pump motors.

Both sensors publish through a `MeasurementPort` port definition, which has an outgoing Real
attribute `reading`.

A `VibrationSensor` part definition has a Real attribute `sampleRate` of 10 kHz and a port
`vibOut` typed by `MeasurementPort`. A `TemperatureSensor` part definition has a Real attribute
`accuracy` of 0.5 degC and a port `tempOut` typed by `MeasurementPort`.

A `DiagnosticUnit` part definition has two ports typed by `MeasurementPort`, `vibIn` and `tempIn`,
and a Real attribute `alarmThreshold` of 7.1 mm/s.

The `MotorMonitor` part definition is made of the parts `vib` (typed by `VibrationSensor`), `temp`
(typed by `TemperatureSensor`) and `diag` (typed by `DiagnosticUnit`), with `vib.vibOut` connected
to `diag.vibIn` and `temp.tempOut` connected to `diag.tempIn`.

A `FaultReport` item definition has two Integer attributes, `faultCode` and `severity`.

The behaviour is a `DiagnoseFault` action definition with an input parameter `window` (Real) and
an output parameter `report` typed by `FaultReport`. It runs four steps in sequence: `acquire`,
`analyse`, `classify`, `publish`.

Requirement `REQ-DIAG-001` ("Vibration alarm"): the monitor shall raise an alarm when the RMS
vibration velocity exceeds 7.1 mm/s. `DiagnosticUnit` satisfies it; test case `TC-DIAG-001`
("Alarm on high vibration", L2) verifies it.
