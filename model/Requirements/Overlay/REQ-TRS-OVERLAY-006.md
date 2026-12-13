---
type: Requirement
id: REQ-TRS-OVERLAY-006
name: "Syscribe shall hash its copy of the base when an overlay is reviewed and warn when the base changes afterwards"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

An overlay **shall** carry `baseHash: blake3:<hex>`, computed by Syscribe with `element_hash`
over the base file's own frontmatter mapping and body before the merge, excluding `origin` and
`sourceStatus` — that is, over `type`, `id`, `name`, `extRef` and the body. No importer computes
or writes a hash.

- `baseHash` **shall** be recorded when an overlay is created — by any write command,
  `import-reqif` or `import-reqif --adopt` — and when `overlay accept` runs. Writing a local field
  to an existing overlay **shall not** change `baseHash`.
- When the current hash of the base differs from `baseHash`, `validate` **shall** raise `W570` on
  the overlay. `W570` **shall** be draft-suppressed on the merged status and gateable with
  `--deny W570`. An overlay with no `baseHash` **shall** be silent in `validate`.
- `syscribe overlay list [--json]` **shall** list every overlay with its target, path and state
  (`current`, `stale`, `unbaselined`).
- `syscribe overlay accept <id|qname> | --all [--dry-run]` **shall** set `baseHash` to the
  current hash.
- `syscribe overlay show <id|qname>` **shall** print the target, the overlay's fields and — with
  git available — a diff of the base's text at the last commit where it matched `baseHash`
  against the current text. Without git, or when no such commit exists, it **shall** print the
  fields and say that no diff is available.

**Acceptance criteria:** with the overlay at `status: approved`: a changed base body raises
`W570`; a changed base `name` or `extRef` raises `W570`; a changed `origin.importedAt` alone does
not; `overlay accept` clears it and `--dry-run` writes nothing; at `status: draft` no `W570` is
raised; `overlay list` reports all three states; `set` of a local field leaves `baseHash`
byte-identical.
