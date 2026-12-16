A multi-storey car park guides drivers to free bays, and we need a model of one parking level.

A parking level has a capacity of 120 bays. Above the bays there is a bay sensor, an ultrasonic unit with a detection range of 2.5 m. The sensor puts out an occupancy signal on its status output: a simple true or false saying whether the bay below it is occupied.

At the ramp there is a guidance display that shows drivers how many bays are free. It has 3 digits, and it takes in the same kind of occupancy signal on its feed input. Within the level, the bay sensor's status output is wired to the display's feed, so the display always knows which bays are taken.

Requirement REQ-PARK-001 (bay detection): each bay sensor shall detect a vehicle within 2.5 m. The bay sensor is responsible for meeting it. Test case TC-PARK-001 (detect parked car), run at test level L2, checks REQ-PARK-001: with a car parked 2 m below the sensor, the sensor must report the bay as occupied.
