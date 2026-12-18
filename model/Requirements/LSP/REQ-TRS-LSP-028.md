---
type: Requirement
id: REQ-TRS-LSP-028
name: "Hover and the activation lens say whether an element is active in the selected configuration and why"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - variability
---

With a configuration selected, the server shall show in hover and in the activation code lens
whether an element is active in it, and why, as `why-active` explains it.

## Behavior

- Hovering an element's id or qualified name, or the `appliesWhen:` key, adds a section: `**Active
  in `<id>`**` or `**Not active in `<id>`**`, the effective `appliesWhen:` (or "no `appliesWhen`", or
  the reason of `REQ-TRS-LSP-027`), the package it is inherited from, and each feature the condition
  names with `selected` or `not selected` in the selection. For another stored Configuration it says
  that it is not the selected one and is validated with the whole model.
- The lens above a gated element (`REQ-TRS-LSPHOVER-001`) reads `active in N of M configurations ·
  active in <id>` or `· not active in <id>`; an element the projection drops with no `appliesWhen:`
  of its own gets a lens `not active in <id>`.
- The `verifiedBy`/`derivedChildren`/suspect-link lens counts only verifiers, children and suspect
  targets active in the selected configuration (GH #383 follow-up).
- With no configuration selected, hover and lenses are unchanged (`REQ-TRS-LSP-025`).
- Hover and lenses read the saved model, like the other navigation requests.
