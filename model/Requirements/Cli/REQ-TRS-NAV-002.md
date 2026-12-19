---
type: Requirement
id: REQ-TRS-NAV-002
name: "impact and follow walk typedBy, element-level and inline"
status: draft
reqDomain: software
reqClass: system
tags:
  - cli
---

A `typedBy:` reference of an element, and a `typedBy:` of one of its inline `features:` entries, shall count as a link from that element to the definition that types it, for `impact` and `follow` (GH #605).

- `impact` shall follow it with the base kind `typedBy`: upstream as `typedBy`, downstream as `typedUsages`. `--kinds typedBy` shall select it, and a `--kinds` list without it shall leave it out.
- A `typedBy:` shall be resolved through the referencing element's enclosing-package scope chain, as the model graph resolves it, so a relative name reaches the same definition.
- `impact --files`/`--since` and `check-staged` shall share these edges: a changed definition reaches the usages it types, and `check-staged` checks them as direct dependants.
- `follow <elem> typedBy` shall walk the element's own and its inline entries' `typedBy:`; `follow <elem> typedUsages` shall walk it in reverse. `typedUsages` shall be a reserved name a declared link type or `inverse` may not reuse.
- The referential-integrity gate of the guarded-write engine (the referrers that block a delete) shall be unchanged: inline `typedBy:` references stay out of it.
