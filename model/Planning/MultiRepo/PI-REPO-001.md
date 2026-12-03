---
type: PlanningItem
id: PI-REPO-001
name: "Composed read-only view of peer repositories (GH #540)"
status: done
itemType: feature
achieves:
  - REQ-TRS-REPO-001
  - REQ-TRS-REPO-002
  - REQ-TRS-REPO-003
  - REQ-TRS-REPO-004
  - REQ-TRS-REPO-005
  - REQ-TRS-REPO-006
  - REQ-TRS-REPO-007
  - REQ-TRS-REPO-008
  - REQ-TRS-REPO-009
  - REQ-TRS-REPO-010
  - REQ-TRS-REPO-011
tags:
  - multi-repo
evidence:
  - ref: TC-TRS-REPO-002
  - ref: TC-TRS-REPO-003
  - ref: TC-TRS-REPO-004
  - ref: TC-TRS-REPO-005
  - path: repo:crates/syscribe/tests/multi_repo_queries.rs
  - ref: TC-TRS-REPO-001
  - ref: TC-TRS-REPO-006
  - ref: TC-TRS-REPO-007
  - ref: TC-TRS-REPO-008
  - ref: TC-TRS-REPO-009
  - ref: TC-TRS-REPO-010
  - ref: TC-TRS-REPO-011
  - ref: TC-TRS-REPO-012
  - path: repo:crates/syscribe/tests/multi_repo_coverage.rs
  - ref: TC-TRS-REPO-013
  - ref: TC-TRS-REPO-014
  - ref: TC-TRS-REPO-015
  - ref: TC-TRS-REPO-016
---

Make the composing model see what a peer element is, not only that it exists
(`ADR-SYS-REPO-001`): feature chains and typed checks across a mount, peer elements in
`n2`/`connectivity`, and read queries that agree with `validate`. Fixtures under
`qual/fixtures/TC-TRS-REPO/`.
