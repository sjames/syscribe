---
id: BENCH-006
domain: Network Communication
difficulty: 3
constructs: [PortDef, PartDef, Requirement, TestCase]
---

An industrial site needs a small wired sensor network with a cellular backhaul.

Two port definitions: `EthernetPort`, with a Real attribute `bitRate`, and `CellularPort`, with a
String attribute `apn`.

A `SensorNode` part definition has a port `eth` typed by `EthernetPort` and a Real attribute
`reportInterval` of 5 s.

A `Switch` part definition has two ports typed by `EthernetPort`, `uplink` and `downlink`, an
Integer attribute `portCount` of 8 and a Real attribute `switchingCapacity` of 16 Gbit/s.

A `Gateway` part definition has a port `lan` typed by `EthernetPort`, a port `wan` typed by
`CellularPort`, and a Real attribute `maxThroughput` of 100 Mbit/s.

The `SiteNetwork` part definition is made of the parts `node` (typed by `SensorNode`), `sw`
(typed by `Switch`) and `gw` (typed by `Gateway`). The node's `eth` port is connected to the
switch's `downlink` port, and the switch's `uplink` port to the gateway's `lan` port.

Requirements: `REQ-NET-001` ("Backhaul throughput"), the gateway shall forward at least
100 Mbit/s, satisfied by `Gateway`; `REQ-NET-002` ("Reporting interval"), every sensor node shall
report at least every 5 s, satisfied by `SensorNode`. Test case `TC-NET-001` ("Gateway throughput",
L3) verifies `REQ-NET-001`.
