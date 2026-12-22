---
type: Requirement
id: REQ-TRS-MINVER-003
name: "Between releases the version is the next minor with a -dev pre-release, and a release tag matches the crates"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-MINVER-001]
breakdownAdr: ADR-SYS-CAPS-001
tags:
  - release
---

After a release `vX.Y.Z` is tagged, the next commit on `main` shall set every crate's version to
`X.(Y+1).0-dev`, and `minVersion` shall compare versions with the pre-release identifier ignored, so
a build of `main` satisfies `minVersion = "X.(Y+1).0"` and release `X.Y.Z` does not (GH #629).

1. {#tag} The release workflow shall fail when the tag is not `v<crate version>` or the crate version
   carries a pre-release identifier.
2. {#docs} `docs/releases/process.md` shall describe the post-release `-dev` step and the tag check.
