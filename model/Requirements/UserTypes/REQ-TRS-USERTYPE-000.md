---
type: Requirement
id: REQ-TRS-USERTYPE-000
name: "Projects can declare their own element types, with typed fields, a lifecycle and admissible links, and author, check and discover them like built-in types"
status: draft
reqDomain: software
reqClass: stakeholder
tags:
  - user-types
---

Syscribe shall let a project declare element types that the format does not name, each with an
identity scheme, typed fields, a lifecycle and the links it may hold, and shall check, author,
query and export elements of a declared type through the same commands, MCP tools and web views
as a built-in type, with the declared vocabulary discoverable by an LLM authoring agent from the
tool itself.

## Rationale

The owner wants to keep non-engineering models (habits, assets, documents, people, journal
entries), and engineering users need kinds such as change requests, suppliers and controls.
Bending a built-in type inherits rules that do not fit; `custom_fields:` on a generic element
has no identity, no typing and no discovery.
