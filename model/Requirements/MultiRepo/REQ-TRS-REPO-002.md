---
id: REQ-TRS-REPO-002
type: Requirement
name: "A connection endpoint's feature chain shall be checked across a repoImports mount: E127/W056 apply to members of peer-typed parts, and a local member error is E127, never E512"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

When a `connections:` endpoint, a structural element's `flowConnections:` `from`/`to`, or its
`successionConnections:` `after`/`before` (GH #540) is a feature chain, the walk **shall**
continue through a member whose type (`typedBy:`, or an inline feature's `typedBy:`) or
`supertype:` resolves to a peer element (`REQ-TRS-REPO-001`). The next segment is then looked
up among that peer element's members: its child elements, its inline `features:` and
`ports:` entries, and the members inherited through its own `supertype:`/`typedBy:` chain,
resolved in the peer's namespace.

- A later segment that is not a member of the peer element **shall** raise `W056`, exactly as
  for a local type.
- A first segment that is not a member of the element holding the connection **shall** raise
  `E127`, whether or not `[repos]` is configured. A connection endpoint is never `E512`.
- A walk that reaches a library type, an unresolved type, or a reference into a peer's own
  peers **shall** stop and accept the rest of the chain, as today.

**Acceptance criteria:** for `HomeHub` with an inline part `sensing` typed by a mounted peer
`SensorUnit` whose ports are `command` and `status`: `sensing.command` is clean,
`sensing.nosuchport` is `W056`, and `nosuchpart.command` is `E127` (not `E512`). The same model
in a single repo gives the same codes.
