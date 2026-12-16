Power and attitude design of a university 3U CubeSat for Earth observation.

Every subsystem, an abstract notion, has a mass. The CubeSat (total mass 4 kg) has a body-mounted solar array (peak power 20 W), a battery (capacity 40 Wh), a power unit (the PCDU) for conditioning and distribution, a flight computer (the OBC, clock frequency 400 MHz), three reaction wheels (max torque 0.002 N*m) and a coarse sun sensor (field of view 60 deg).

Power travels on a power bus that has a voltage; data on an on-board data bus with an integer address. The array's power output feeds the PCDU solar input; the PCDU battery I/O exchanges power with the battery power I/O; the PCDU bus output powers the power input of the flight computer and of the wheels. The OBC's data bus commands the wheels' data input, and the sun sensor's data output feeds the flight computer's data bus.

Satellite modes: it starts in Detumble; detumble complete leads to Nominal; low battery leads to Safe; ground resume returns it to Nominal.

REQ-SAT-001 (power positive): be power positive in every mode. Accepted ADR-SAT-001 (body-mounted array with 40 Wh battery) breaks it into REQ-SAT-002 (array power), at least 20 W at beginning of life, met by the solar array, and REQ-SAT-003 (battery capacity), at least 40 Wh, met by the battery.

Test TC-SAT-001 (array illumination test), level L2, checks REQ-SAT-002: under an AM0 solar simulator, at least 20 W. TC-SAT-002 (battery capacity test), level L2, checks REQ-SAT-003: a full battery at C/5 discharge gives at least 40 Wh. TC-SAT-003 (orbit power balance), level L4, checks REQ-SAT-001: in nominal mode over ten simulated orbits, state of charge never trends down.
