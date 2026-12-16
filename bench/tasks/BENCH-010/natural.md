We are designing a wall-mounted smart thermostat, keeping hardware and software apart.

The thermostat is a whole-system assembly of three hardware units: an MCU (clock frequency 64 MHz, flash size 512 KiB), a temp sensor chip (resolution 0.0625 degC) and a relay driver for the heater (switching current 3 A). The MCU reads the sensor chip over an I2C bus, which has a clock rate, from its i2c pins to the chip's. It drives the relay over a GPIO line, a digital output whose level is true or false, from its gpio pin to the relay's.

Two software units run on the MCU: the control firmware, the temperature control loop, with a setpoint step of 0.5 degC and a control period of 1 s; and the sensor driver, with a poll interval of 250 ms.

REQ-THERM-001 (temperature regulation), for software: hold the room within 0.5 degC of the setpoint; the control firmware meets it. REQ-THERM-002 (heater switching), for hardware: switch a heater load of up to 3 A; the relay driver meets it.

Test TC-THERM-001 (hold setpoint), level L4, checks REQ-THERM-001: at a 21 degC setpoint in a test room over 2 h the room stays within 20.5 to 21.5 degC. Test TC-THERM-002 (relay load test), level L2, checks REQ-THERM-002: 1000 switchings of a 3 A resistive load all succeed.
