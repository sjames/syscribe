---
type: Requirement
id: REQ-TRS-REQEXPL-002
name: "The Requirements Explorer creates and links requirements and tests from the graph through the guarded write"
status: draft
reqDomain: software
reqClass: system
tags:
  - server
---

`syscribe-server`'s Requirements Explorer (REQ-TRS-REQEXPL-001) shall let a user create a child requirement or a verifying TestCase of a requirement, and link existing elements by `satisfies:`, `verifies:` and `derivedFrom:`, from the selected node (GH #362; phase 6 of GH #269).

## Behavior

- `GET /api/req-graph/edit-options?for=<id|qname>` says what can be written from an element: the relations it can hold (`outgoing`: `satisfies` for an architecture element, `verifies` for a TestCase, `derivedFrom` for a requirement) and those another element can hold towards it (`incoming`, for a requirement). For a requirement it also proposes a child (the next free id of its id area as `next-id` allocates it, live reservations skipped and nothing reserved; its package; `reqClass` `system` under a stakeholder requirement, else `derived`; its `reqDomain`; the `breakdownAdr`s its existing children use, most used first, and the accepted ADRs to choose from) and a TestCase (the next free `TC-` id of the same area, the package of a TestCase that verifies it or of one of the same area, else the requirement's; `testLevel` L2).
- `POST /api/req-graph/create` `{parent, kind: requirement|testCase, name, id?, package?, breakdownAdr?, reqClass?, reqDomain?, testLevel?, doc?, dryRun?}` writes a `status: draft` Requirement with `derivedFrom: [parent]` (and the `breakdownAdr`), or a draft TestCase with `verifies: [parent]` and a Gherkin skeleton.
- `POST /api/req-graph/link` `{source, kind: satisfies|verifies|derivedFrom, target, breakdownAdr?, dryRun?}` adds `target` to the source's list, keeping the existing entries. The source holds the reference (§12.1): an architecture element satisfies, a TestCase verifies, a requirement derives from; the target is a requirement. A `breakdownAdr` given with `derivedFrom` is set on the source.
- Every write goes through the same guarded-write engine as `POST`/`PUT /api/elements` (candidate copy, re-validation, the reference gate, the read-only overlay and peer refusals) and answers in the same shape: `200` with `written`, `reason`, `newErrors`, `newWarnings`, `resolvedErrors`, `resolvedWarnings` and `diff` (`create` adds `id` and `qname`). Before anything is staged, a write is refused, with the reason, when an element does not resolve by exact id or qualified name, the parent is not a requirement, the kind or relation is unknown, the source or target has the wrong type, the link already exists, the id is in use or malformed, the package is malformed, the name is empty, or the `breakdownAdr` is not an ADR. `dryRun: true` previews (delta and diff) and writes nothing.
- A committed write reloads the model and broadcasts the live-reload event; the explorer then redraws the graph and keeps the element selected. The detail pane offers the two creations (for a requirement) and "Add a link", each with Preview and commit buttons, and shows the refusal reason or the findings the write adds or resolves.
