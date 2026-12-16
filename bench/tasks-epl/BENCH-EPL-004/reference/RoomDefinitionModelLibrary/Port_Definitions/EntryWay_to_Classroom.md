---
type: PortDef
name: EntryWay_to_Classroom
features:
  - name: student
    typedBy: RoomDefinitionModelLibrary::Flow_Definitions::Student
    direction: in
    isReference: true
  - name: teacher
    typedBy: RoomDefinitionModelLibrary::Flow_Definitions::Teacher
    direction: in
    isReference: true
  - name: furniture
    typedBy: RoomDefinitionModelLibrary::Flow_Definitions::Furniture
    direction: in
    isReference: true
  - name: air
    typedBy: RoomDefinitionModelLibrary::Flow_Definitions::Air
    direction: in
    isReference: true
---

Doorway into the classroom.
