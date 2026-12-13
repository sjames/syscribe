---
type: Requirement
id: REQ-TRS-OVERLAY-004
name: "An overlay shall be merged into its base before resolution and validation, adding fields only"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

The walker **shall** merge each overlay into its base element before name resolution and
validation, so that every downstream consumer — resolution, validation, reverse indices,
coverage, the matrix, PLE projection, baselines, suspect links, queries, MCP, LSP and the web
UI — sees one element of the base's type carrying the fields of both files.

- The merge **shall** operate on the YAML mappings before deserialization and **shall** record,
  per field, whether it came from the base, the overlay or a default.
- It **shall** run before tagged-value completion, derived-field computation and configuration
  inheritance, and **shall** strip `overlays:` and `baseHash:` from the merged element.
- An overlay **shall** only add fields. An overlay that sets a source-owned field
  (REQ-TRS-OVERLAY-002) or `importedFrom` **shall** raise `E572` naming the field; that field
  **shall** be ignored and the remaining fields **shall** still be merged.
- The overlay's body **shall** be kept as the element's *local notes*, separate from the base
  body: never appended to or replacing it, searched by `find`, excluded from the suspect
  projection, and included in the baseline seal. A baseline manifest **shall** record the
  overlay path alongside the base path.
- The merged element's file **shall** remain the base file; the overlay path **shall** be
  recorded on the element.

**Acceptance criteria:** an imported `Requirement` whose overlay sets `derivedFrom:` and
`breakdownAdr:` is listed by `trace` among its parent's derived children; an overlay
`appliesWhen:` excludes it from `validate --config` of a configuration that does not select the
feature; with an active TestCase verifying the imported id and `status: approved` in the overlay,
no `W002` is raised and `trace` lists the TestCase; an overlay with `name:` raises `E572` and the
base name is kept; editing only the overlay body raises no `W090` on links to the requirement but
does raise baseline drift on an `approved` baseline that contains it; `find` matches a word that
occurs only in the local notes; MCP `get_element` reports the base file as the element's path.
