Our plant wants early warning of bearing faults on its pump motors.

Each motor gets a motor monitor made of three units: a vibration sensor (an accelerometer on the bearing housing, sampling at a sample rate of 10 kHz), a temperature sensor on the bearing with an accuracy of 0.5 degC, and a diagnostic unit that evaluates what the two sensors measure. Both sensors deliver a measurement as a single real-valued reading. The vibration sensor sends its reading out on its vibration output to the diagnostic unit's vibration input; the temperature sensor sends its reading on its temperature output to the diagnostic unit's temperature input. The diagnostic unit raises an alarm above an alarm threshold of 7.1 mm/s.

Diagnosing a fault works on one measurement window, a real number given as input, and produces a fault report, which carries a whole-number fault code and a whole-number severity. The diagnosis runs in four steps, strictly one after the other: acquire, then analyse, then classify, then publish.

Requirement REQ-DIAG-001 (vibration alarm): the monitor shall raise an alarm when the RMS vibration velocity exceeds 7.1 mm/s. The diagnostic unit is responsible for meeting it. Test case TC-DIAG-001 (alarm on high vibration), at test level L2, checks REQ-DIAG-001: given a vibration of 8 mm/s RMS, the diagnostic unit must raise an alarm.
