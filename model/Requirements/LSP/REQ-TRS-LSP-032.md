---
type: Requirement
id: REQ-TRS-LSP-032
name: "W002 and W305 get a new verifying TestCase with the next free id"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCodeActionsADR
tags:
  - codeaction
  - quickfix
---

For `W002` and `W305` the server shall offer "Create TestCase", a new `TestCase` file that
verifies the Requirement.

## Behavior

- The id is the next free id (`next-id` logic, live reservations skipped, nothing reserved) after
  the Requirement's own id area under the `TC` prefix (`REQ-TRS-LSP-014` → `TC-TRS-LSP-…`).
- The file is the `syscribe template TestCase` skeleton with no example reference left, `status:
  active`, `verifies:` set and one `scaffold-gherkin` scenario stub.
- `testLevel` is L1 for a leaf, L4 for a parent (`W305` needs integration level), L3 for
  `verificationMethod: analysis`, L5 for `demonstration` or `asilLevel: D`.
- It is placed beside the test cases that verify neighbouring requirements, else beside those of
  the same id area, else in any test case directory.
