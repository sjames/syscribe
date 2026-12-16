---
id: BENCH-EPL-004
domain: Building Services
difficulty: 4
constructs: [PartDef, PortDef, Part]
source: "sysml/src/examples/Room Model/RoomModel.sysml"
---

Re-express a classic block-diagram exercise: a hallway that opens onto a classroom and a storage
room, and the things that move between them.

The things that move are four part definitions: `Air`, `Furniture`, `Student` and `Teacher`.

Two port definitions describe the doorways, each as a set of incoming references: 
`EntryWay_to_Classroom` lets in `student` (a `Student`), `teacher` (a `Teacher`), `furniture` (a
`Furniture`) and `air` (an `Air`); `EntryWay_to_Storageroom` lets in only `furniture` (a
`Furniture`) and `air` (an `Air`).

The rooms are three part definitions. `Classroom` has a port `classEntry` typed by
`EntryWay_to_Classroom`. `Storageroom` has a port `storageEntry` typed by
`EntryWay_to_Storageroom`. `Hallway` has two ports typed by the conjugates of those port
definitions: `hallExit_to_Classroom` (conjugate of `EntryWay_to_Classroom`) and
`hallExit_to_Storageroom` (conjugate of `EntryWay_to_Storageroom`).

The configuration is a part `roomContext` (no definition) with three parts: `c` typed by
`Classroom`, `s` typed by `Storageroom` and `h` typed by `Hallway`. Six named flows connect them:
`HallToClassroom_Air`, `HallToClassroom_Furniture`, `HallToClassroom_Student` and
`HallToClassroom_Teacher` go from `h.hallExit_to_Classroom` to `c.classEntry`, each for the
matching item (`air`, `furniture`, `student`, `teacher` respectively, on both ends);
`HallToStorageroom_Air` and `HallToStorageroom_Furniture` go from `h.hallExit_to_Storageroom.air`
to `s.storageEntry.air` and from `h.hallExit_to_Storageroom.furniture` to
`s.storageEntry.furniture`.

Keep the definitions in a library package `RoomDefinitionModelLibrary` with sub-packages
`Part_Definitions` (the rooms), `Port_Definitions` and `Flow_Definitions` (the moving things),
and the context in a package `Room_Configuration`.
