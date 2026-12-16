---
type: Part
name: roomContext
features:
  - name: c
    type: Part
    typedBy: RoomDefinitionModelLibrary::Part_Definitions::Classroom
  - name: s
    type: Part
    typedBy: RoomDefinitionModelLibrary::Part_Definitions::Storageroom
  - name: h
    type: Part
    typedBy: RoomDefinitionModelLibrary::Part_Definitions::Hallway
flowConnections:
  - name: HallToClassroom_Air
    from: h.hallExit_to_Classroom.air
    to: c.classEntry.air
  - name: HallToClassroom_Furniture
    from: h.hallExit_to_Classroom.furniture
    to: c.classEntry.furniture
  - name: HallToClassroom_Student
    from: h.hallExit_to_Classroom.student
    to: c.classEntry.student
  - name: HallToClassroom_Teacher
    from: h.hallExit_to_Classroom.teacher
    to: c.classEntry.teacher
  - name: HallToStorageroom_Air
    from: h.hallExit_to_Storageroom.air
    to: s.storageEntry.air
  - name: HallToStorageroom_Furniture
    from: h.hallExit_to_Storageroom.furniture
    to: s.storageEntry.furniture
---

The rooms and their interconnection in context.
