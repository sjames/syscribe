We're designing a volumetric infusion pump for hospital wards; it has a mass of 2.1 kg and contains a peristaltic pump drive (maximum rate 999 mL/h), a downstream pressure sensor (occlusion limit 100 kPa), a dose controller (rate accuracy 5 %) and a user panel (key count 12). The controller sends the rate demand, a flow command, from its command output to the drive's command input; the sensor sends the line pressure from its pressure output to the controller's pressure input.

Controller infusion states: from Idle, start infusion moves it to Infusing; a pause request moves Infusing to Paused, and start infusion resumes it; occlusion detected moves Infusing to Alarm, where it stays.

REQ-INF-001 (safe delivery): the pump shall deliver the prescribed dose safely. Accepted ADR-INF-001 (pressure-based occlusion detection: detect occlusions from line pressure, control the rate in closed loop) breaks it down into REQ-INF-002 (occlusion detection), detect a downstream occlusion within 30 s, met by the pressure sensor; and REQ-INF-003 (rate accuracy), delivered rate within 5 % of the set rate, met by the dose controller.

Test TC-INF-001 (occlusion alarm), level L2, checks REQ-INF-002: infusing at 100 mL/h, clamping the line makes the pump alarm within 30 s. Test TC-INF-002 (gravimetric rate check), level L2, checks REQ-INF-003: 1 h at 100 mL/h delivers 95 g to 105 g.
