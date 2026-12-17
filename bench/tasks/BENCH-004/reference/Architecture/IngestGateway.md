---
type: PartDef
name: IngestGateway
status: draft
features:
  - name: forward
    type: Port
    typedBy: Interfaces::DocumentPort
  - name: maxUploadSize
    typedBy: ScalarValues::Real
    value: 2
    unit: GB
---

Accepts uploads.
