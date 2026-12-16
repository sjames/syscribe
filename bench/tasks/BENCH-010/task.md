---
id: BENCH-010
domain: Embedded Device
difficulty: 4
constructs: [PortDef, PartDef, Requirement, TestCase]
---

A building-automation start-up is designing a wall-mounted smart thermostat. Keep the hardware
and the firmware apart: software runs on hardware by allocation, never by composition.

Hardware. Two port definitions: `I2cPort`, with a Real attribute `clockRate`, and `GpioPort`, with
a Boolean attribute `level`. The `Mcu` hardware part definition has a Real attribute
`clockFrequency` of 64 MHz, a Real attribute `flashSize` of 512 KiB, a port `i2c` typed by
`I2cPort` and a port `gpio` typed by `GpioPort`. The `TempSensorChip` hardware part definition has
a Real attribute `resolution` of 0.0625 degC and a port `i2c` typed by `I2cPort`. The
`RelayDriver` hardware part definition has a Real attribute `switchingCurrent` of 3 A and a port
`gpio` typed by `GpioPort`.

The `Thermostat` system part definition is made of the parts `mcu` (`Mcu`), `sensor`
(`TempSensorChip`) and `relay` (`RelayDriver`). It connects `mcu.i2c` to `sensor.i2c` and
`mcu.gpio` to `relay.gpio`.

Software. The `ControlFirmware` software part definition has a Real attribute `setpointStep` of
0.5 degC and a Real attribute `controlPeriod` of 1 s. The `SensorDriver` software part definition
has a Real attribute `pollInterval` of 250 ms. Both are allocated to `Mcu`.

Requirements: `REQ-THERM-001` ("Temperature regulation", software), the thermostat shall hold the
room within 0.5 degC of the setpoint, satisfied by `ControlFirmware`; `REQ-THERM-002` ("Heater
switching", hardware), the thermostat shall switch a heater load of up to 3 A, satisfied by
`RelayDriver`. Test case `TC-THERM-001` ("Hold setpoint", L4) verifies `REQ-THERM-001`, and
`TC-THERM-002` ("Relay load test", L2) verifies `REQ-THERM-002`.
