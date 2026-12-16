---
id: BENCH-012
domain: Vehicle Traffic
difficulty: 5
constructs: [PortDef, PartDef, StateDef, ItemDef, Requirement, ADR, TestCase]
---

A road authority is replacing the controller of a four-arm urban intersection and wants a model
of the new installation, including emergency-vehicle preemption.

Port definitions: `PhaseCmdPort` with an Integer attribute `aspect`, `DetectionPort` with a
Boolean attribute `present`, and `PreemptPort` with an Integer attribute `approach`.

An abstract `SignalHead` part definition has a port `cmdIn` typed by `PhaseCmdPort` and a Real
attribute `lampPower` of 12 W. Two part definitions specialize it: `VehicleSignalHead`, with a
Real attribute `lensDiameter` of 300 mm, and `PedestrianSignalHead`, with a Boolean attribute
`hasCountdown` set to true.

Detectors: a `LoopDetector` part definition with a port `detOut` typed by `DetectionPort`; a
`PushButton` part definition with a port `detOut` typed by `DetectionPort`; a
`PreemptionReceiver` part definition with a port `preemptOut` typed by `PreemptPort` and a Real
attribute `range` of 500 m.

The `IntersectionController` part definition has the ports `vehicleCmd` and `pedCmd` (both
`PhaseCmdPort`), `loopIn` and `buttonIn` (both `DetectionPort`) and `preemptIn` (`PreemptPort`),
and the Real attributes `minGreen` of 7 s, `allRed` of 2 s and `pedClearance` of 12 s. It
exhibits the `PhaseCycle` state machine.

The `Intersection` part definition is made of `controller` (`IntersectionController`),
`vehicleHeads` (`VehicleSignalHead`, multiplicity 8), `pedHeads` (`PedestrianSignalHead`,
multiplicity 8), `loops` (`LoopDetector`, multiplicity 4), `buttons` (`PushButton`, multiplicity
8) and `receiver` (`PreemptionReceiver`). It connects `controller.vehicleCmd` to
`vehicleHeads.cmdIn`, `controller.pedCmd` to `pedHeads.cmdIn`, `loops.detOut` to
`controller.loopIn`, `buttons.detOut` to `controller.buttonIn` and `receiver.preemptOut` to
`controller.preemptIn`.

`PhaseCycle` has the states `MainGreen` (initial), `AllRed`, `SideGreen` and `Preempted`.
`MainGreen` goes to `AllRed` on `PedCall`; `AllRed` goes to `SideGreen` on `ClearanceElapsed`;
`SideGreen` goes to `MainGreen` on `ClearanceElapsed`; `MainGreen` and `SideGreen` both go to
`Preempted` on `PreemptRequest`; `Preempted` goes to `MainGreen` on `PreemptCleared`. The four
signals are item definitions.

Top requirement `REQ-ISC-001` ("Safe phase sequencing"): the intersection shall never show
conflicting greens. Under the accepted decision `ADR-ISC-001` ("Fixed all-red interval with
receiver-based preemption") it is broken down into `REQ-ISC-002` ("All-red interval"), every
phase change shall include an all-red interval of 2 s, satisfied by `IntersectionController`,
and `REQ-ISC-003` ("Preemption range"), an approaching emergency vehicle shall be detected
500 m from the stop line, satisfied by `PreemptionReceiver`; both derive from `REQ-ISC-001`.
`TC-ISC-001` ("All-red timing", L2) verifies `REQ-ISC-002`; `TC-ISC-002` ("Preemption at 500 m",
L3) verifies `REQ-ISC-003`; `TC-ISC-003` ("Conflict monitor", L4) verifies `REQ-ISC-001`.
