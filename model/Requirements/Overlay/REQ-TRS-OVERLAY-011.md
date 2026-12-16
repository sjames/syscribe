---
type: Requirement
id: REQ-TRS-OVERLAY-011
name: "import-reqif --adopt shall convert an existing imported package to a read-only package with overlays"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

`syscribe import-reqif --adopt <package> [--label <label>] [--dry-run]` **shall** convert an
existing package of requirements to the read-only form in one step:

- set `importedFrom: <label>` (default `reqif`) on the package `_index.md`;
- for each element file, move every local field into a new overlay at the default location,
  recording `baseHash` over the resulting base;
- leave the source-owned content unchanged;
- for a base whose body was extended locally (headings or code fences, as `body_is_enriched`
  detects today), copy the whole body into the overlay's local notes and list the file, so the
  next full-rewrite `--update` loses nothing;
- refuse (exit 1, nothing written) if the package is already an `importedFrom:` package or if any
  overlay it would create already exists.

`--dry-run` **shall** print, per file, the fields that would move and whether the body is copied.
`--commit`/`--by` **shall** apply. There is no reverse command.

**Acceptance criteria:** adopting a package imported with today's `import-reqif` and then edited
locally gives merged elements whose MCP `get_element` fields equal those before, and `validate`
findings equal to those before apart from file paths; no base raises `E574`; an enriched body
appears in the overlay's local notes and survives a following `--update`; a second `--adopt` is
refused.
