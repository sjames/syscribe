---
type: Requirement
id: REQ-TRS-OVERLAY-003
name: "An Overlay file shall name one imported element by its stable id, and dangling, misplaced, duplicate or misdirected overlays shall be reported"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

A file with `type: Overlay` **shall** carry `overlays: <ref>`. The target **shall** be matched
exactly — by stable id, or by qualified name for a package — with no fuzzy or trailing-segment
matching. An overlay **shall not** be a model element: it has no qualified name of its own,
takes no part in name resolution, `E101` or `E108`, and does not appear in `list`, `find`, `ls`,
reverse indices or exports except as the overlay of its target.

- An `overlays:` that is missing or matches nothing **shall** raise `E570`.
- A target that is not a `Requirement` or `Package` base file (REQ-TRS-OVERLAY-001) — a native
  element, another element type, or a `[repos]` peer element — **shall** raise `E571`; the
  message **shall** say that a native element is edited directly and that phase 1 overlays only
  imported requirements and packages.
- Two overlays naming the same target **shall** raise `E573` on each, naming the other file, and
  **neither** shall be merged.
- An overlay located inside an `importedFrom:` subtree **shall** raise `W571`.
- An overlay that raises `E570`, `E571` or `E573` **shall not** be merged into anything.

An overlay may live anywhere else in the model; moving an overlay file **shall** change nothing
but its path. Tools that create overlays (REQ-TRS-OVERLAY-008, -010, -011) **shall** write them to
`<[overlays] dir>/<base relative path>`, where `[overlays] dir` in `.syscribe.toml` defaults to
`Overlays`: a requirement overlay named `<id>.md`, a package overlay as the `_index.md` of the
mirrored directory.

**Acceptance criteria:** fixtures for each of `E570` (dangling and missing field), `E571`
(native `Requirement`, imported-package `PartDef`, peer requirement), `E573` and `W571`; a
trailing-segment reference raises `E570`; an overlay appears in no `list`/`find` output; its file
stem equal to the target id raises no `E108`; moving an overlay file to another directory gives
the same findings.
