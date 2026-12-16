We're adding adaptive cruise control (ACC) to a sedan.

The ACC system has a front long-range radar sensor (maximum range 200 m), a wheel speed sensor, the ACC controller and an electronic throttle actuator. The radar sends the distance to the vehicle ahead from its range output to the controller's range input; the wheel speed sensor sends the vehicle speed from its speed output to the controller's speed input; the controller sends a throttle demand from its throttle output to the actuator's command input. All are real numbers.

The controller keeps a time gap of 1.8 s and allows a maximum set speed of 160 km/h. Its ACC modes: it starts Off; power on (driver switches ACC on) takes it to Standby; engage takes it to Active; cancel (driver cancels or brakes) returns it to Standby.

REQ-ACC-001 (time gap): in active mode the vehicle shall keep a time gap of 1.8 s to the vehicle ahead; the controller meets it. REQ-ACC-002 (detection range): the system shall detect vehicles up to 200 m ahead; the radar sensor meets it.

Test TC-ACC-001 (hold time gap), level L3, checks REQ-ACC-001: behind a lead vehicle at 100 km/h, the gap settles at 1.8 s. Test TC-ACC-002 (detect at 200 m), level L2, checks REQ-ACC-002: a target 200 m ahead, the radar reports its distance.
