---
id: REQ-TRS-REPO-007
type: Requirement
name: "An item or question reference to a peer element shall resolve against the peer element's own items: check-ref resolves it, and a dangling one cited in a local body is W092"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

An item reference (`REQ-X#slug`, `REQ-X#5`, `REQ-X item 5`) or a question reference
(`PI-Y#Q3`) whose element part names a peer element (`REQ-TRS-REPO-001`), and no local element,
**shall** be looked up in that peer element's own body, read-only (GH #546):

- **`check-ref <ref>`** **shall** report it as resolved, naming the item (number, anchor, first
  line of text) or the question, the peer element and its repo (`[repo <alias>]`). It exits 0.
  A missing item or question **shall** be reported as unresolved with the same reason a local
  one gives (for example the anchors that do exist), and exits 1.
- A **local** element body citing a missing item of a peer requirement **shall** raise `W092` on
  the local file, naming the citation and the repo. A citation that resolves raises nothing.
  Findings never go on a peer file.

**Acceptance criteria:** with peer `REQ-SEN-001` defining item anchor `report-temp`:
`check-ref REQ-SEN-001#report-temp` resolves and names `sensing`;
`check-ref REQ-SEN-001#no-such-item` exits 1 listing `report-temp`; a local body citing
`REQ-SEN-001#no-such-item` is `W092`; the clean hub, which cites `REQ-SEN-001#report-temp`,
has no `W092`.
