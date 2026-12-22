---
type: Requirement
id: REQ-TRS-CAPS-004
name: "No registry entry claims a release newer than the binary, and the definition of done names the capability entry"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CAPS-001]
breakdownAdr: ADR-SYS-CAPS-001
tags:
  - contract
  - release
---

The test suite shall fail when a model-format capability's `since` is above the core version
(major.minor.patch, pre-release and build metadata ignored) of the binary that carries the registry
(GH #629).

1. {#checklist} The discoverability checklist in `docs/releases/process.md` shall list a
   `modelFormat` capability entry for every change after which a model can state something an older
   release ignores: a new field, element type or `.syscribe.toml` key, a new value form of an
   existing key, a new meaning of a key on one type, or a new nested key.
2. {#notes} The release-notes template in `docs/releases/process.md` shall carry a `Capabilities:`
   line that names the capability entries the release adds.
