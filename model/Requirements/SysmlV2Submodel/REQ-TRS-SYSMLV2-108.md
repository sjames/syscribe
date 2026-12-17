---
type: Requirement
id: REQ-TRS-SYSMLV2-108
name: "The derived sequence diagram follows an action a part performs by subsetting"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-007]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - sequence
---

When a `PartDef` or `Part` is the subject of a derived `Sequence` diagram (`REQ-TRS-SEQ-001`), a
`performs:` entry that names its action only by `subsets:` (`{name: drive, subsets: [Drive]}`, as
`perform action drive :> Drive;` is ingested) shall be followed like one named by `typedBy:`: its
first `subsets:` target is resolved from the part's namespace outwards (an ingested reference is
written relative to it), then from the model root, and the action's steps are drawn. A performed
`Action` usage with no sub-actions of its own contributes its definition's (`typedBy:`) steps.

Left over after GitHub #558 (GitHub #568).
