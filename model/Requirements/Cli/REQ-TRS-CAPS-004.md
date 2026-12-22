---
type: Requirement
id: REQ-TRS-CAPS-004
name: "A new frontmatter field, element type or config table fails the suite until a capability covers it"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CAPS-001]
breakdownAdr: ADR-SYS-CAPS-001
tags:
  - contract
  - release
---

The test suite shall fail when a `RawFrontmatter`/`ColdFrontmatter*` field, an `ElementType`
variant or a top-level `.syscribe.toml` table the configuration loader accepts is in neither a
capability's `covers` nor the frozen list of what v0.66.0 read (GH #629).

1. {#dangling} It shall fail when a `covers` entry names a field, type or table that does not exist.
2. {#since} It shall fail when a capability's `since` is above the core version of the binary.
3. {#checklist} The discoverability checklist and the release-notes template shall name the
   capability entry, for the changes the test cannot see: a new value form of an existing key, a new
   meaning of a key on one type, a new nested key.
