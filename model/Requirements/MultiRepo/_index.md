---
type: Package
name: MultiRepo
---

Requirements for seeing peer-repository content from a composing model (§14): peer elements
are kept and looked up read-only, feature chains and typed checks cross a `repoImports:` mount,
and the analysis and read commands show peer elements. All derive from `REQ-TRS-REPO-000` and
are governed by `ADR-SYS-REPO-001` (`Decisions::ComposedPeerViewADR`).
