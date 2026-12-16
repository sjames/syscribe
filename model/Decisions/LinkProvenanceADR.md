---
type: ADR
id: ADR-SYS-LINKPROV-001
name: "Evidence codes on trace links: how a link was asserted and who reviewed it"
status: accepted
tags:
  - traceability
  - agents
---

## Context

A `satisfies:` or `verifies:` an agent guessed looks exactly like one an engineer reviewed, and
both count for coverage (`W002`, `W300`). Bioinformatics met this decades ago: every Gene Ontology
annotation carries an evidence code saying whether a curator asserted it or a pipeline inferred it,
and consumers filter on it. Published work on validating trace links with language models (TVR,
TraceLLM) reports useful but imperfect accuracy, so its verdicts are worth recording and are not a
substitute for review.

`ADR-SYS-SUSLINK-001` deliberately stores no "accepted by" next to a baseline: there, history in
git is enough, because nothing is computed from it. Here the validator computes coverage from it,
also for models outside git and for links mounted from elsewhere, so it has to be in the file.

## Decision

1. **Storage.** The source element, which holds the link (§12.1), may carry `linkProvenance:`, a
   map keyed by the target exactly as authored, like `traceBaselines:`. One entry covers every link
   from that source to that target. The link fields themselves keep their shape.
2. **Vocabulary.** `method` is `manual`, `agent`, `imported`, `inferred` or `unknown`. `agent` and
   `inferred` need review before they are trusted; `manual` and `imported` do not. `unknown` is the
   same as no entry. Optional: `by`, `date`, `note`, `reviewedBy`, `reviewedAt`, and `check`.
3. **A check is not a review.** `check` records the verdict of an external validator
   (`confirmed`, `rejected`, `uncertain`). A confirmation changes nothing about coverage; a
   rejection withholds credit until a person reviews the link.
4. **Review is a person's.** An agent may not write or change `reviewedBy`/`reviewedAt`, nor drop or
   relabel an entry that still needs review, as it may not answer a question reserved to a person.
   A review naming an `[agents] actors` author, or the actor that asserted the link, does not count.
5. **Coverage is opt-in.** With `[traceability] require_reviewed_links = true`, a link that needs
   review gives no credit to `W002`, `W003`, `W300`, `W305`, `W306`, the parent roll-up and `W310`.
   `unattributed_links = "uncounted"` extends that to links with no known provenance, because an
   agent that records nothing would otherwise be trusted. Reports that list links still list them.
6. **No model calls.** `link-review export` writes candidate links with their text and content
   hashes; `link-review ingest` reads verdicts back and refuses the whole file if one is malformed
   or was made against content that has changed.
7. **Reviewing also baselines.** `link-review accept` captures the target's suspect baseline, so a
   later change to the target raises `W090` on the reviewed link.

## Consequences

- Existing models are unchanged: without the key nothing new is reported, and without entries
  nothing is discounted.
- Proposing links that do not exist yet (link recovery) is out of scope: ingest refuses a verdict
  on a link the model does not have.
- The restriction on agents is a guard rail, as in `ADR-SYS-AGENTPOLICY-001`: it binds tools that
  name their actor, not a hand edit.
