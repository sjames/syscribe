---
type: Requirement
id: REQ-TRS-LSP-042
name: "The type hierarchy walks the derivedFrom trace and supertype specialization: parents and supertypes up, derived children and subtypes down"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - traceability
---

The server shall answer the standard type hierarchy requests (`textDocument/prepareTypeHierarchy`,
`typeHierarchy/supertypes`, `typeHierarchy/subtypes`) with the requirement breakdown and the
`supertype:` specialization between definitions, so an editor's built-in Type Hierarchy view shows
both without custom UI.

## Behavior

1. {#prepare} `prepareTypeHierarchy` returns one item: the element whose stable id or qualified name
   is under the cursor, else the element the document defines. A position in no element's file gives
   `null`.
2. {#supertypes} `supertypes` of an item are the elements its `derivedFrom:` names, in the order
   written; `subtypes` are the elements whose `derivedFrom:` names it (its derived children), sorted by
   id, else qualified name. Expanding an item again walks the next level, so a leaf requirement's
   supertypes, followed upwards, give its whole parent chain.
3. {#specialization} For an element with `supertype:` (a `PartDef`, `PortDef`, `ItemDef`, … — every
   type whose `supertype:` the resolver resolves), `supertypes` are the elements its `supertype:` names
   (a string or a list, in the order written, each resolved outward from the element's own namespace
   as `E110` resolves it), and `subtypes` are the elements whose `supertype:` names it, sorted as
   derived children are. A library type or a `[repos]` peer that resolves to no element of the model
   is not listed. Requirements keep `derivedFrom:` (GH #385 owner decision).
4. {#extends} A `links:` entry of a user-defined link type that `extends: derivedFrom` with
   `coverage` on counts as a `derivedFrom:` entry, exactly as in the `derivedChildren` reverse index;
   the item's `detail` names the link type (`via <type>`).
5. {#item} An item's `name` is the element's stable id for an id-identified type, else its name, else
   the last segment of its qualified name; its `detail` the type, status and label, its `kind` the kind of its element type
   (`REQ-TRS-LSP-047`), its `uri` the element's file, and its `data` the qualified name that the
   follow-up requests read. A reference that resolves to nothing is not listed.
6. {#variant} With a configuration selected (`syscribe.configuration`, `REQ-TRS-LSP-025`), an element
   not active in it is left out of `supertypes` and `subtypes`, for `derivedFrom:` and `supertype:`
   alike. With none selected the answers do not
   depend on the setting.
7. {#saved} The answers are computed over the saved model, as `definition` and `references` are.
   Nothing is written.
