---
id: BENCH-001
domain: Vehicle Traffic
difficulty: 1
constructs: [PartDef, PortDef, Requirement]
---

A city traffic department needs a simple model of a pedestrian-crossing traffic light.

Define a `TrafficLight` part definition. It has a Real attribute `cycleTime` of 90 s, a port
`cmdIn` typed by a `ControlPort` port definition through which the roadside cabinet sends its
commands, and a part `heads` typed by a `LampHead` part definition with multiplicity 3 (red,
amber and green).

The `LampHead` part definition has a Real attribute `wattage` of 15 W.

The `ControlPort` port definition carries an incoming Integer attribute `phase`.

Record one requirement, `REQ-TLIGHT-001` ("Signal cycle"): the traffic light shall complete a full
signal cycle in no more than 90 s. The `TrafficLight` part definition satisfies `REQ-TLIGHT-001`.
