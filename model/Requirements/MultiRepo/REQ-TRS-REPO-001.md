---
id: REQ-TRS-REPO-001
type: Requirement
name: "The tool shall keep each loaded peer repository's elements and look a cross-repo reference up to the peer element it names, read-only and in the peer's own namespace"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

When `[repos]` is configured (§14), the tool **shall** keep the elements of every loaded peer
model, not only their qualified names and stable ids, and **shall** resolve a cross-repo
reference to the **peer element** it names (`ADR-SYS-REPO-001`). A reference resolves to a
peer element through, in this order: a `repoImports:` mount path (`<package>::<as>::X`, the
most specific mount winning), a global stable id, an exact peer-native qualified name, or the
trailing `::` segments of a peer qualified name. A reference that resolves locally always
resolves to the local element.

- A peer element's own references **shall** resolve in the peer's namespace, never the local
  one. A reference from a peer into that peer's own peers is not followed.
- Peer elements are **read-only**: the composing model **shall not** report findings against a
  peer file, and no writing command (`set`, `move`, the MCP/web write tools) **shall** modify
  one.
- Whatever counted as a resolved cross-repo reference before this requirement **shall** still
  count as resolved: no new `E512`.

**Acceptance criteria:**

- In a composition whose peer has its own root `_index.md` and a top-level package with the
  same name as a local one, `validate` reports no duplicate or clash finding and no finding on
  any peer file.
- The clean `REQ-TRS-TYPE-021` composition stays clean.
- A deliberately broken peer element (for example an unresolved `typedBy:` inside the peer)
  produces no finding in the composing model's `validate`.
