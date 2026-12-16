---
type: Requirement
id: REQ-TRS-OVERLAY-008
name: "Every writer shall write local fields of an imported element to its overlay, and a file-layer guard shall refuse writes to base files"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

Every merged imported element **shall** carry a *local write target*: its overlay path, or the
path at which its overlay will be created (REQ-TRS-OVERLAY-003).

- Every command that writes a local field **shall** write it to the local write target, creating
  the overlay with `baseHash` when none exists, and **shall** name the file it wrote. This
  **shall** cover at least: `set` (scalar fields, `<list>.add`/`.remove`, `amendment.add`,
  `question.*`), `applies-when --set`/`--clear`, `suspect accept` (`traceBaselines`), `bind`,
  `params`, MCP `update_element` and every guarded MCP write tool, web `PUT`/`PATCH`, and LSP code
  actions.
- A guard in the file-write layer (`fsio`) **shall** refuse any write, rename or delete of a base
  file and the creation of a new element file inside an `importedFrom:` subtree, in every
  process; only the importer code path **shall** be exempt. A refused CLI write **shall** exit 1.
- Setting a source-owned field **shall** be refused with a message naming the label: "change it
  in <label> and re-import". `move` of an imported element, MCP `delete_element`/`move_element`/
  `create_element` into an imported package, and web `DELETE` of a base **shall** be refused.
- `move` of a native element **shall** rewrite references inside overlay files as it does inside
  element files, and **shall not** rewrite inside a base file.
- `--dry-run`, `--commit` and `--by` **shall** behave as for any other write, with the overlay as
  the written file; `--expect-hash` **shall** compare against the merged element's `contentHash`.

**Acceptance criteria:** `applies-when REQ-IMP-001 --set FEAT-FA` on an element with no overlay
creates `Overlays/Imported/REQ-IMP-001.md` with `overlays:`, `baseHash:` and `appliesWhen:`, and
leaves the base byte-identical; `set REQ-IMP-001 tags.add x` and `suspect accept` on a link it
holds write only the overlay; `set REQ-IMP-001 name=New` and `move REQ-IMP-001 …` exit 1;
`move` of a native requirement named in an overlay's `derivedFrom:` updates the overlay and leaves
a base body mentioning it unchanged; MCP `delete_element` of a base returns a refusal; a web
`PUT` of a local field writes the overlay.
