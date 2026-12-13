---
type: Package
name: Overlay
---

Requirements for imported, read-only requirements and the `Overlay` files that add local fields
to them without touching the imported file. All derive from `REQ-TRS-OVERLAY-000` and are
governed by `ADR-SYS-OVERLAY-001` (`Decisions::ImportedOverlayADR`). The scope covers declaring an
imported package, the split of fields between the base file and the overlay, merging at load
time, detecting changes to the base, enforcing read-only on every write path, integration with
`import-reqif`, migration of existing imports, the contract for other importers, and
discoverability.

The member requirements are listed by `syscribe show Requirements::Overlay` (generated from
this directory — not maintained here).
