---
type: Requirement
id: REQ-TRS-NAV-001
name: "A subsets reference is a link on every neighbour and impact surface"
status: draft
reqDomain: software
reqClass: system
tags:
  - cli
  - mcp
---

A `subsets:` reference of an element, and a `subsets:` of one of its inline `features:` entries, shall count as a link from that element to the subsetted feature on every surface that lists an element's neighbours or follows its links (GH #600).

- `refs` and `links` shall list the element as `subsets` (element-level) or `feature.subsets` (inline entry); `context` shall list it among the downstream neighbours of the target and the target among its upstream neighbours.
- `impact` shall follow it with the base kind `subsets`: upstream as `subsets`, downstream as `subsettedBy`. `--kinds subsets` shall select it.
- `follow <elem> subsets` and `follow <elem> subsettedBy` shall walk it forward and in reverse.
- The MCP graph shall hold it: an element-level entry as a `subsets` edge, an inline entry as a `featureSubsets` edge from the owner, so `neighbors`, `graph_query` and `impact` reach it. A `featureSubsets` edge shall not take part in the subsets cycle check (`E018`).
- An inline entry that names an inherited feature with no element of its own adds no link, and no error.
- Projection shall treat an inline entry's `subsets:` as a structural reference of its owner, like the element's own `subsets:`.
