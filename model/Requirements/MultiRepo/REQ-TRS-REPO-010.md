---
id: REQ-TRS-REPO-010
type: Requirement
name: "requirement-coverage, coverage and matrix shall offer an opt-in --repos view that adds the peer requirements local elements reference, judged by local evidence only"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

`requirement-coverage`, `coverage` and `matrix` **shall** accept `--repos` (GH #543). With it,
and with `[repos]` configured, the report adds every **peer** requirement (`REQ-TRS-REPO-001`)
that a local element references through `verifies:`, `satisfies:`, `derivedFrom:` or
`refines:`, including a `links:` type that extends one of them. Each peer requirement
**shall** be graded exactly as a local requirement would be, using **local** evidence only:

- local TestCases that verify it, with their recorded results;
- local elements that satisfy it;
- its derived children among the local requirements.

Each peer requirement is tagged `[repo <alias>]` in text and carries `"repo": "<alias>"` in
JSON.

Without `--repos` every report is unchanged. The validation rules (`W002`, `W305`, `W300`)
**shall not** change, and the peer's own reports never change either. A peer requirement that
no local element references is not added.

**Acceptance criteria:** on the clean hub, `requirement-coverage --repos` and
`coverage --repos` list `REQ-SEN-001 [repo sensing]`, which local `TC-HUB-001` verifies, so it
is not shown as unverified, and `REQ-SEN-PARENT-001 [repo sensing]`, which `REQ-HUB-001`
derives from. They do not list `REQ-SEN-SIL-001`, which nothing local references. Without
`--repos` neither report mentions a peer requirement. `requirement-coverage --repos --json`
carries `"repo": "sensing"` on the peer entries.
