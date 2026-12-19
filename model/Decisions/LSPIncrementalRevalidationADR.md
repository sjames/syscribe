---
type: ADR
id: ADR-SYS-LSP-006
name: "Incremental revalidation: parse incrementally, keep full validation as the single linear reference, memoize per overlay; no per-finding cache"
status: accepted
tags:
  - lsp
  - diagnostics
  - performance
  - validator
amendments:
  - date: 2026-12-19
    by: sjames
    reason: 'The guarded-write engine (MCP, web, CLI) revalidates through the same splice, with guarded_write_cached as the reference (owner decision, GH #583).'
    kind: clarification
---

## Context

GH #429 asks that typing stay responsive on large product lines: after a one-file edit the
whole-model findings within 300 ms on a 10,000-element model in a release build, identical to a full
validation (`REQ-TRS-LSP-053`). The issue suggested revalidating only the affected subgraph, with
per-package caching of the resolver and of findings.

The measurement came first (`TC-TRS-LSP-055`, `stage_timer`). On a synthetic 10,000-element product
line (feature model, ten Configurations, requirement trees decomposed by ADRs, satisfying PartDefs,
typed Parts, L2/L3 TestCases, `appliesWhen:` gates), release build:

- walk and parse 430 ms; resolver 8 ms; full validation 903 ms;
- of the validation, three passes took 730 ms, each quadratic in the model size: the cycle check
  mapped every graph node back to its file by scanning all elements (291 ms); the per-configuration
  coverage check (`W015`) scanned every TestCase for each requirement and Configuration (200 ms); the
  suspect-link scan hashed the target of every trace link, baselined or not, though `validate` reads
  only the baselined ones (240 ms);
- every other pass, the 4,000-line per-element loop included, was linear: 22 ms for that loop, under
  30 ms for any single pass.

The LSP already parsed incrementally (GH #382: the edited document is parsed and spliced into a copy
of the loaded elements), so the 2.4 s debug whole-model pass was the validation, and the validation
was slow only because of the quadratic passes.

The validator is one function of some 9,700 lines with several hundred rules that read the resolver,
reverse indices and global sets built in the same run. A per-element or per-package finding cache
needs, for every rule, the set of elements its findings depend on, and its invalidation is correct
only if those sets are: a rule added later that reads one more element silently breaks it, and a
property test can only sample the edits that would show it.

## Decision

1. **Parse incrementally; validate fully.** `syscribe_model::incremental::Revalidator`, built once
   per load, splices the edited documents' elements into the loaded model at the positions a walk
   gives them, reruns the walker passes that read other elements, and calls the full
   `validate_with_config` (or `validate_projected` for a selected Configuration) on the result. Edits
   a walker pass resolves across files re-walk instead (`REQ-TRS-LSP-053#identical`). Full validation
   is the only rule implementation: the incremental path adds none.
2. **Validation stays linear.** A pass must not scan the model per element. The three quadratic
   passes were made linear (an index of the files by qualified name, an index of the TestCases by the
   requirement they verify, and a suspect-link scan for `validate` that neither resolves nor hashes a
   link with no baseline: unresolved targets in a projection fell back to two whole-model scans each);
   one validation, and one projection, builds one resolver where it built several. The benchmark
   `TC-TRS-LSP-055` measures each stage (`stage_timer`) and fails above the target in release.
3. **Memoize per overlay state.** The findings of one overlay (and selection) are computed once and
   kept for the last few states; the spliced elements of the last overlay likewise. The publish for
   every open document, quick-fix verification and an edit undone to a known state reuse them.
4. **No per-finding or per-package finding cache, and no delta-updated resolver.** Rejected for the
   correctness risk above; the resolver is rebuilt in 8 ms. Reconsider only when the benchmark shows
   a linear validation over the target, and then per pass, with the pass's read set stated where the
   pass is written and covered by the property test (`TC-TRS-LSP-054`).

## Consequences

- One-file-edit revalidation of the 10,000-element models meets the 300 ms target in release: on the
  product line 11 ms to splice and 172 ms for the whole-model findings, 260–270 ms for the projection
  of a Configuration; on the flat model 77 ms. A full validation of the product line went from 903 ms
  to 191 ms, and the CLI `validate` gains the same, since the fixes are in the validator. The
  projection is the closest to the target and the first to watch.
- The findings equal a full validation by construction; `TC-TRS-LSP-054` checks the splice (positions,
  walker passes, re-walk triggers) and the memo against a full walk and validation over random edits.
- Validation cost still grows with the model, linearly: a model several times larger, or a new pass
  that is not linear, reopens point 4. The benchmark is the guard.
- `ADR-SYS-LSP-001` chose full reload over incremental parsing until latency mattered; this decision
  keeps full reload on save and narrows "incremental" to parsing and memoization, not validation.

## Addendum (2026-12-19): guarded writes (GH #583)

The guarded-write engine (MCP write tools, the web server's write routes, CLI `set`/preview and
change-impact) revalidates through the same splice: the edit still runs in a candidate copy, the
files it changed are found by a stat pass and spliced into the loaded model
(`mutate::guarded_write_live`, `Revalidator::splice`), and anything a splice cannot reproduce
walks the copy. `guarded_write_cached` stays the reference path, sharing one judge core, and a
property test holds the two to equal outcomes. Because the spliced candidate carries the real
paths, checks that read git history (`W096`, `W324`) see the real repository rather than the
untracked copy. A copy-free path for writes that declare what they touch was considered and
deferred. Requirement: `REQ-TRS-MCP-050`.
