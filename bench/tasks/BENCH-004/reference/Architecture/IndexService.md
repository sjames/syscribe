---
type: PartDef
name: IndexService
status: draft
features:
  - name: maxQueryLatency
    type: ScalarValues::Real
    value: 200
    unit: ms
satisfies:
  - REQ-ARCH-002
---

Full-text index answering searches.
