---
type: PartDef
name: ArchiveSystem
status: draft
features:
  - name: gateway
    type: Part
    typedBy: Architecture::IngestGateway
  - name: store
    type: Part
    typedBy: Architecture::RecordStore
  - name: index
    type: Part
    typedBy: Architecture::IndexService
connections:
  - from: gateway.forward
    to: store.intake
---

The document archive.
