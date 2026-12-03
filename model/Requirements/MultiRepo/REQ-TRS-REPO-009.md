---
id: REQ-TRS-REPO-009
type: Requirement
name: "Integrity-level consistency (E841, E842, E843, W808) shall be checked against a peer target's declared level, without propagating any level across the repo boundary"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

When the target of `derivedFromSafetyGoal:`, `derivedFrom:` or `satisfies:` is a peer element
(`REQ-TRS-REPO-001`), the integrity-level rules **shall** compare the local element's
`asilLevel`/`silLevel` with the level the peer element **declares** (GH #544):

- `E841`/`E842`/`E843`: the peer target declares a level and the local element declares none.
- `W808`: the local level is lower than the peer target's and the local element has no
  `breakdownAdr:`.

The finding goes on the local file, with the peer's repo in the message. No level is
propagated into either model: the check reads only levels written on the two elements, so
§14.4 rule 3 (propagation does not cross repo boundaries) still holds.

**Acceptance criteria:** a local part that `satisfies:` a peer requirement declaring
`silLevel: 3` raises `E843` when it declares no level, and `W808` when it declares `silLevel: 1`
with no `breakdownAdr:`. A local requirement with no level that `derivedFrom:` such a peer
requirement raises `E842`. The clean composition, where the peer requirements declare no
level, raises none of them.
