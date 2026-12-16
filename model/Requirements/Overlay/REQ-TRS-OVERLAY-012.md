---
type: Requirement
id: REQ-TRS-OVERLAY-012
name: "Any importer that follows the documented contract shall produce base files Syscribe accepts, without running a Syscribe command"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

The spec **shall** document the importer contract:

1. mark the package with `importedFrom: <label>`;
2. write each file with only source-owned fields (REQ-TRS-OVERLAY-002);
3. keep ids stable across re-imports, since overlays are keyed by id;
4. never reuse an id that an overlay names;
5. write nothing outside its `importedFrom:` subtree.

An importer following it **shall** need no Syscribe command and **shall** compute no hash. Nothing
in validation or the write paths **shall** depend on which tool wrote a base file.

**Acceptance criteria:** a fixture package written by hand (label `dng`, no `origin:`) validates
with exit 0, accepts overlays through `applies-when --set`, and — with the overlay at
`status: approved` — raises `W570` after a base edit; the same requirements written by
`import-reqif` give identical findings and MCP `get_element` output apart from the label and
`origin`; the spec section that documents overlays (reachable from `syscribe spec`) lists the
five rules.
