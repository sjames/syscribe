---
type: ADR
id: ADR-SYS-REPO-001
name: "Composed read-only view of peer repositories: peer elements are loaded and looked up in their own namespace, so checks, queries and analysis see what a peer element is, not only that it exists"
status: accepted
tags:
  - multi-repo
---

## Context

Multi-repository composition (§14, `REQ-TRS-TYPE-021`) loads each `[repos]` peer by walking its model, then keeps only two sets of strings: the peer's qualified names and its stable ids. That is enough to say a cross-repo reference **exists**, and nothing more. Every rule, query and analysis that needs to know what the target **is** (its type, domain, status, members, ports or links) falls through:

- A feature chain through a part typed by a peer element stops at the boundary, so a `connections:` endpoint `sensing.nosuchport` is never checked (`E127`/`W056` cannot fire; GH #540). A local member error in a `[repos]` model is mislabelled `E512` "cross-repo".
- `n2` and `connectivity` see no mounted part and no edge to one (GH #540).
- `check-ref`, `show`, `links`, `find`, `trace`, `who-verifies` and `impact` report a peer element as unresolved or not found, while `validate` accepts the same reference. The tools contradict each other.
- Type-dependent rules skip a peer target: `E104`, `E105`, `E312`, `E313` and `E315` never fire across a mount. Rules with no peer fallback raise false errors: `breakdownAdr:` naming a peer ADR (`E311`), `refines:` naming a peer requirement (`E316`), a deployment package allocated to a peer hardware part (`E314`).

The hierarchical product-line work (`ADR-SYS-HPLE-001`) hit the same limit and worked around it by walking peer models again inside the validator for its own needs.

## Decision

1. **Keep the peer model.** `LoadedRepo` keeps the elements the loader already walks, plus a `Resolver` over them, behind an `Arc` so that cloning a `ValidateConfig` stays cheap. Nothing is walked twice.
2. **One lookup.** `ValidateConfig::peer_element(reference)` returns the peer element and its repo. It tries the same forms `peer_resolves` already accepts, in order: a mount path (`<package>::<as>::X`), a global stable id, an exact peer-native qualified name, and the unique trailing `::` segments of one. `peer_resolves` becomes `peer_element(..).is_some()`, so what counts as resolved does not change.
3. **A peer element lives in its own namespace.** Its own references (`typedBy:`, `supertype:`, `derivedFrom:` …) resolve with the peer's resolver, never the local one. A walk that reaches a reference into a peer's own peers stops leniently, as it does today for a library type. Repos are not followed transitively.
4. **Read-only and never re-validated.** The composing model reports findings only against its own files. A defect inside the peer belongs to the peer's own `validate`. A rule that needs peer-internal state (for example whether a peer requirement has derived children, for `E312`) computes it inside the peer's namespace, and the finding goes on the local element holding the reference. Writing commands (`set`, `move`, MCP and web writes) never touch a peer element.
5. **Every rule that inspects a target treats a peer target like a local one.** Its type, domain, status and members are read from the peer element. Only the location of the finding differs, as in point 4.
6. **Peers are visible and labelled.** Where a query or analysis shows an element, a peer element appears under its mount path when it lies under a mount, else under its peer-native qualified name. It is always tagged with its repo (`[repo <alias>]` in text, `"repo": "<alias>"` in JSON). Local elements are unchanged.

## Rejected alternatives

- **Merge peer elements into the local element list.** Qualified names clash: every peer has a root package and often the same top-level packages. A peer's own references would resolve against the wrong namespace, and the local validator would report findings on peer files.
- **A lean per-element member table** (type, ports, status) instead of whole elements. It costs less memory, but each consumer would need its own plumbing. Queries such as `show` need the body and the whole frontmatter anyway, so that table would grow back into the element.
- **Leave it to consumers.** A workbench or script could read peer files and check them itself. That breaks the rule that Syscribe is the single source of model semantics.

## Consequences

- The composing model now sees broken connections, wrong link targets and domain mismatches across a mount. Peer content that is wrong in the local context therefore raises new errors that were silently passed before. These are real defects, and the release notes say so.
- A long-running process (MCP, LSP, web server) holds the peer models for its lifetime. The memory cost is about one more model of the peer's size, which was already walked and dropped at load time. Watching peer directories for changes is out of scope.
- **Out of scope**, kept as a follow-on: coverage of peer requirements from the composing model's view. Local test cases that verify a peer requirement do not make it count as verified in `requirement-coverage`, `W002`/`W305` or `matrix`, and peer elements are not added to the local reverse indices that drive those rules. The web UI and MCP read tools pick up the lookup through the shared library, but get no peer-specific UI.
