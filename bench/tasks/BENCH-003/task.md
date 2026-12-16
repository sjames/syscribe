---
id: BENCH-003
domain: Vehicle Traffic
difficulty: 2
constructs: [PortDef, PartDef, Requirement, TestCase]
---

A multi-storey car park guides drivers to free bays. Model one parking level.

An `OccupancyPort` port definition carries an outgoing Boolean attribute `occupied`.

A `BaySensor` part definition sits above each bay. It has a Real attribute `detectionRange` of
2.5 m and a port `status` typed by `OccupancyPort`.

A `GuidanceDisplay` part definition shows the free bays at the ramp. It has a port `feed` typed by
`OccupancyPort` and an Integer attribute `digits` of 3.

A `ParkingLevel` part definition has an Integer attribute `capacity` of 120 and two parts:
`sensor`, typed by `BaySensor`, and `display`, typed by `GuidanceDisplay`. Inside the level the
sensor's `status` port is connected to the display's `feed` port.

Requirement `REQ-PARK-001` ("Bay detection"): each bay sensor shall detect a vehicle within 2.5 m.
The `BaySensor` part definition satisfies it. Test case `TC-PARK-001` ("Detect parked car", test
level L2) verifies `REQ-PARK-001`: given a car parked 2 m below the sensor, the sensor reports
the bay as occupied.
