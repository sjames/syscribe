---
type: PartDef
name: IngestGateway
status: draft
features:
  - name: forward
    type: Port
    typedBy: Interfaces::DocumentPort
  - name: maxUploadSize
    type: ScalarValues::Real
    value: 2
    unit: GB
---

Accepts uploads.
