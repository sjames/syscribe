---
type: InterfaceDef
name: Mounting
status: draft
ends:
  - name: axleMount
    typedBy: VehicleDefinitions::AxleMountIF
  - name: hub
    typedBy: VehicleDefinitions::WheelHubIF
flowConnections:
  - from: axleMount.transferredTorque
    to: hub.appliedTorque
---

The definition of the interface for mounting a Wheel to an Axle.
