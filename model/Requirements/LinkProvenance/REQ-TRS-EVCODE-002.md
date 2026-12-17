---
type: Requirement
id: REQ-TRS-EVCODE-002
name: "An element records the provenance of its trace links"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-EVCODE-001]
breakdownAdr: ADR-SYS-LINKPROV-001
tags:
  - traceability
---

An element shall accept `linkProvenance:`, a map from a link target as authored to `{method, by?, date?, note?, check?, reviewedBy?, reviewedAt?}` with `method` one of `manual`, `agent`, `imported`, `inferred`, `unknown`. A malformed map or entry shall be `E332`. An entry for a target the element does not link to shall be `W330`. The field shall not take part in the suspect projection.

An element without a file of its own — a `foreignFormat:` plugin's, an `annotationFormat:` package's, a `sysmlSubmodel: true` package's, or a `FeatureModel` sheet's `featureTree:` entry — shall keep its entries on its anchor (the file that holds its `elementBaselines:`, REQ-TRS-SUS-LINKS-009) in `elementLinkProvenance:`, a map from the element's qualified name to a map of the same shape as `linkProvenance:` (GH #575):

- Every reader — the coverage gate `require_reviewed_links`, the states, `E332`/`W330`/`W331`/`W332`, `show`, `export-html`, `link-review list|export` and the MCP `link_review_list` — shall read the anchor's entry for such an element; for a target the anchor has no entry for, the element's own `linkProvenance:` (if its source format carries one) is read, but a review recorded there does not count (`W331`): only the anchor is guarded against an agent's review.
- `link-review accept|record|ingest` shall write such an element's entries there; the element's own source is never written.
- The rule that only a person reviews a link (REQ-TRS-EVCODE-004) shall hold for `elementLinkProvenance:` exactly as for `linkProvenance:`, in the CLI's write guard and in MCP's guarded write, including an entry under a key that names no element.
- `elementLinkProvenance:` on any other element is `W047`; an entry keyed by a qualified name that is not an element without a file of its own under that anchor is `W097`; the field shall not take part in the suspect projection.
