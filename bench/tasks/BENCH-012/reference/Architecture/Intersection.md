---
type: PartDef
name: Intersection
status: draft
features:
  - name: controller
    type: Part
    typedBy: Architecture::IntersectionController
  - name: vehicleHeads
    type: Part
    typedBy: Architecture::VehicleSignalHead
    multiplicity: '8'
  - name: pedHeads
    type: Part
    typedBy: Architecture::PedestrianSignalHead
    multiplicity: '8'
  - name: loops
    type: Part
    typedBy: Architecture::LoopDetector
    multiplicity: '4'
  - name: buttons
    type: Part
    typedBy: Architecture::PushButton
    multiplicity: '8'
  - name: receiver
    type: Part
    typedBy: Architecture::PreemptionReceiver
connections:
  - from: controller.vehicleCmd
    to: vehicleHeads.cmdIn
  - from: controller.pedCmd
    to: pedHeads.cmdIn
  - from: loops.detOut
    to: controller.loopIn
  - from: buttons.detOut
    to: controller.buttonIn
  - from: receiver.preemptOut
    to: controller.preemptIn
---

The four-arm intersection.
