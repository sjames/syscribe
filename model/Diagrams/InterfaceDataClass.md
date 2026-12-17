---
type: Diagram
name: InterfaceDataClass
diagramKind: Class
subject: Interfaces
include:
  - TelemetryPortDef
  - TelemetryPortReceiverDef
  - TelemetryConnectionDef
  - ControlPortDef
  - Items::TelemetryPacket
  - Items::ControlCommand
  - Items::GPSFix
  - Enumerations::FlightMode
---

Class and data diagram **derived from the model** (`REQ-TRS-VIS-034`, GH #366): the telemetry and control
port definitions with their flow features and operations, the telemetry connection as an association with
the multiplicity at each end, and the data they carry — the item definitions with their typed, unit-bearing
attributes and the `FlightMode` enumeration with its literals.
