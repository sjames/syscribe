---
id: BENCH-EPL-003
domain: Vehicle Traffic
difficulty: 2
constructs: [PartDef, PortDef, InterfaceDef]
source: "sysml/src/examples/Vehicle Example/VehicleDefinitions.sysml"
---

Write the library of definitions a road-vehicle model is built from, as a package of reusable
part, port and interface definitions. No usages are needed yet.

Part definitions: `Vehicle`, with an attribute `mass` of type `ISQ::MassValue`; `Transmission` and
`AxleAssembly`, with no features; `Axle`, with two ports `leftMountingPoint` and
`rightMountingPoint`, both typed by `AxleMountIF`; `Wheel`, with a port `hub` typed by
`WheelHubIF`; and `Lugbolt`, with an attribute `tighteningTorque` of type `ISQ::TorqueValue`.

Port definitions, each carrying a single torque attribute of type `ISQ::TorqueValue`: `DriveIF`
with an incoming `driveTorque`, `AxleMountIF` with an outgoing `transferredTorque`, and
`WheelHubIF` with an incoming `appliedTorque`.

Finally, an interface definition `Mounting` describes how a wheel is mounted on an axle. It has two
ends, `axleMount` typed by `AxleMountIF` and `hub` typed by `WheelHubIF`, and a flow from
`axleMount.transferredTorque` to `hub.appliedTorque`.
