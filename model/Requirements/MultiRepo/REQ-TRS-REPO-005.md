---
id: REQ-TRS-REPO-005
type: Requirement
name: "Rules that inspect a reference target shall apply to a peer target exactly as to a local one, with the finding on the local element"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

A validation rule that inspects the type, domain, status, members or derived children of the
element a reference names **shall** apply when that element is a peer element
(`REQ-TRS-REPO-001`). It reads those properties from the peer element, computed in the
peer's own namespace. The finding goes on the **local** element that holds the reference.
In particular:

| Reference | Rule applied to a peer target |
|---|---|
| `verifies:` | `E104` (target not a native Requirement) |
| `derivedFrom:` | `E105` (target not a native Requirement) |
| `satisfies:` | `E312` (peer requirement has derived children in its own model), `E313` (domain mismatch) |
| `supertype:`/`typedBy:` | `E315` (software/hardware cross-domain reference) |
| `verifiesElement:` | `E129` (target not a PartDef/InterfaceDef/ActionDef/StateDef) |
| `refines:` | `E316` (target not a Requirement/RequirementDef); a peer requirement is a valid target |
| `breakdownAdr:` | resolves to a peer element: `E311` only when it is not an `ADR`; `W303` when it is `proposed` and the requirement is `approved` or later |
| `allocatedTo:` | a peer element with `domain: hardware` satisfies `E314` for a deployment package |
| `links.<type>` | `E634` (target type not permitted) |

A rule's link-type relaxation (`relax`) applies to a peer target as to a local one. A peer
target does not enter the local reverse indices (`verifiedBy`, `satisfiedBy`,
`derivedChildren`, `refinedBy`); coverage is out of scope (`ADR-SYS-REPO-001`).

**Acceptance criteria:** a composition holding each wrong reference in the table raises the
same code as the same model in a single repo, on the local file. A peer ADR named by
`breakdownAdr:`, a peer requirement named by `refines:`, and a peer hardware part named by a
deployment package's `allocatedTo:` raise no `E311`/`E316`/`E314`.
