---
type: Requirement
id: REQ-TRS-REPO-000
name: "A composing model sees what a peer-repository element is, so checks, analysis and queries work across a repoImports mount as they do inside one repository"
status: draft
reqDomain: software
reqClass: stakeholder
tags:
  - multi-repo
---

Syscribe shall treat an element in a `[repos]` peer as a real element of the composition, not
only as a name that exists. A model split across repositories shall get the same checks,
interface analysis and query answers as the same model in one repository, without the peer
model ever being changed or re-validated by the composing one (GH #540).
