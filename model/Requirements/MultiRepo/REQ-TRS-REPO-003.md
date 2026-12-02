---
id: REQ-TRS-REPO-003
type: Requirement
name: "n2 and connectivity shall include peer elements reached across a repoImports mount, labelled with their repo"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

The interface-analysis commands **shall** see peer elements (`REQ-TRS-REPO-001`, GH #540):

- **`n2 <scope>`**: a part of the scope element whose type resolves to a peer element
  **shall** appear on the axis, as a local part typed by a local element does. A
  `connections:` entry of the scope whose endpoints reach that part **shall** fill the
  corresponding cell. In text the peer axis entry carries `[repo <alias>]`; in JSON it carries
  `"repo": "<alias>"`.
- **`connectivity <root>`**: an outbound link from a local element to a peer element (feature
  typing, `typedBy:`, `supertype:`, `satisfies:`, `allocatedTo:`, a connection to one of its
  ports) **shall** appear as an edge to a node for that peer element, tagged with its repo.
  Links inside the peer model are not followed: a peer node is a leaf.

**Acceptance criteria:** with the `REQ-TRS-REPO-002` composition, `n2 Products::HomeHub` no
longer prints "(no parts in scope)" but lists `SensorUnit [repo sensing]`, and
`connectivity Products::HomeHub` lists a `featureTyped` edge to the peer `SensorUnit`. The
single-repo output is unchanged.
