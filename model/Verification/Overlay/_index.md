---
type: Package
name: Overlay
---

Test cases for imported, read-only requirements and `Overlay` files (`REQ-TRS-OVERLAY-*`,
`ADR-SYS-OVERLAY-001`). Leaf test cases (L2) verify `REQ-TRS-OVERLAY-001..013` one by one,
against temporary models built from `qual/fixtures/TC-TRS-OVERLAY`; the integration test case
(L3) verifies the stakeholder parent `REQ-TRS-OVERLAY-000` across the whole lifecycle: import,
local overlay, re-import, review, prune.
