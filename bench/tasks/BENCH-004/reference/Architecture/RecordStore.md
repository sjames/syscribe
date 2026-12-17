---
type: PartDef
name: RecordStore
status: draft
features:
  - name: intake
    type: Port
    typedBy: Interfaces::DocumentPort
  - name: storageCapacity
    typedBy: ScalarValues::Real
    value: 40
    unit: TB
  - name: retentionYears
    typedBy: ScalarValues::Integer
    value: 10
satisfies:
  - REQ-ARCH-001
---

Stores the records.
