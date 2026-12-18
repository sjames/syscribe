---
type: Requirement
id: REQ-TRS-REQGRAPH-002
name: "The requirement graph is cached per model version and a truncated neighbourhood says what it left out"
status: draft
reqDomain: software
reqClass: system
tags:
  - server
---

`syscribe-server` shall answer the Requirements Explorer's graph requests of REQ-TRS-REQGRAPH-001 from a cache kept per model version, so a large model does not recompute the neighbourhood on every request, and shall mark the nodes a truncated neighbourhood cut short (GH #362).

## Behavior

- The relations of the whole model, resolved once, and every element's node are kept per model version and per configuration (none, or the `config=` one). `GET /api/req-graph` and `/api/req-graph/overview` answer from them; `/api/req-graph` also keeps its serialized answer per normalised query (root, depth, limit, the set of edge kinds, configuration), so a repeated query returns the same bytes. Both stores are bounded.
- Every reload of the model (the file watcher's, or the one after a guarded write) starts a new model version and empties the cache: an answer never describes an older model. An error answer (400, 404) is not cached.
- The response header `x-syscribe-cache` says how an answer was produced: `hit` (the whole answer was cached), `index` (walked the cached relations) or `miss` (they were computed). The JSON is the same in all three cases.
- When the node cap truncates a neighbourhood (`truncated: true`), every returned node within the requested depth that has neighbours left out carries `more: N`, the number of them. Nothing carries `more` when nothing was cut. The explorer draws a "+N more" stub on such a node: on the root it raises the node cap by N (up to the server's maximum of 2000), on any other node it recentres the graph on it.
