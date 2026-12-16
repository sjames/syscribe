---
type: Requirement
id: REQ-TRS-OVERLAY-010
name: "import-reqif shall write read-only base files into an imported package and never modify an overlay"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

When `import-reqif --into <package>` creates the package, it **shall** set `importedFrom: reqif`
on its `_index.md`. When the target package is an `importedFrom:` package:

- It **shall** write only source-owned fields (REQ-TRS-OVERLAY-002) to base files, including
  `origin: {document, importedAt}`, writing through the importer's exemption from the base-file
  guard (REQ-TRS-OVERLAY-008).
- For a new requirement it **shall** also create a seeded overlay with `status: draft`, the
  `--class` and `--domain` values, and `baseHash`. It **shall never** modify or delete an existing
  overlay.
- `--update` **shall** rewrite the whole base file from the source: no partial rewrite and no
  preserved local body.
- The `extRef` join that keeps ids stable **shall** be limited to the `--into` package's subtree.
- New ids **shall** skip every id named by an overlay's `overlays:`, including dangling ones;
  `next-id` **shall** do the same.
- An existing base whose `extRef: reqif:<id>` is absent from the document **shall** be reported as
  `missing in source`; `--prune` **shall** delete such base files and leave their overlays in
  place (which then raise `E570`).

When the target package is not an `importedFrom:` package, `import-reqif` **shall** behave as
today.

**Acceptance criteria:** a first import creates a package with `importedFrom: reqif`, base files
with no local fields and one seeded overlay per requirement, and validates with exit 0; after
setting an overlay to `status: approved`, a re-import with a changed text rewrites the base,
leaves the overlay byte-identical and raises `W570`; `--prune` of a removed object deletes the
base, and its overlay raises `E570`; a following import of a new object does not reuse the pruned
id; two imported packages with the same foreign id keep separate base files; importing into a
non-imported package matches today's output.
