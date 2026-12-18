---
type: Requirement
id: REQ-TRS-LSP-032
name: "W002 and W305 get a new draft verifying TestCase with the next free id"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPQuickFixVerificationADR
tags:
  - codeaction
  - quickfix
---

For `W002` and `W305` the server shall offer "Create draft TestCase", a new `status: draft`
`TestCase` file that verifies the Requirement.

## Behavior

- The id is the next free id (`next-id` logic, live reservations skipped, nothing reserved) after
  the Requirement's own id area under the `TC` prefix (`REQ-TRS-LSP-014` → `TC-TRS-LSP-…`).
- The file is the `syscribe template TestCase` skeleton with no example reference left, `status:
  draft`, `verifies:` set and one `scaffold-gherkin` scenario stub.
- A draft does not verify, so the `W002`/`W305` remains until the scenario is written and the test
  case is activated. The action is offered when applying it in memory adds no finding apart from the
  gaps allowed on a new file (`ADR-SYS-LSP-005`).
- The title names the id, the level, the Requirement and the new file, and says the test case is
  to be activated once written: "Create draft TestCase TC-… (L1) verifying REQ-…: new file …;
  activate it when written".
- `testLevel` is L1 for a leaf, L4 for a parent (`W305` needs integration level), L3 for
  `verificationMethod: analysis`, L5 for `demonstration` or `asilLevel: D`.
- It is placed beside the test cases that verify neighbouring requirements, else beside those of
  the same id area, else in any test case directory.
