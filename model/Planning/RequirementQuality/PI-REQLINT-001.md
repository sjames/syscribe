---
type: PlanningItem
id: PI-REQLINT-001
name: "Requirement quality lint with a project glossary (GH #586)"
status: done
itemType: feature
achieves: [REQ-TRS-REQLINT-001]
tags:
  - research
  - requirements
evidence:
  - path: repo:crates/syscribe-model/src/req_lint.rs
  - path: repo:crates/syscribe-model/src/glossary.rs
  - path: repo:crates/syscribe/src/reqlint.rs
  - path: repo:crates/syscribe/src/lsp/reqlint.rs
  - path: repo:crates/syscribe/tests/req_lint.rs
  - path: repo:crates/syscribe/tests/req_lint_surfaces.rs
  - path: repo:crates/syscribe/tests/req_lint_example.rs
  - path: repo:examples/requirement-lint/README.md
  - path: repo:docs/model-guide/requirement-lint.md
  - ref: TC-TRS-REQLINT-011
  - commit: '32421686'
  - commit: 2ac071a0
---

No requirement-smell check existed. A 2026 study found such checks give many false positives when they see one requirement without project context, so the glossary of defined terms comes with the lint.

Decided in `ADR-SYS-REQLINT-001` (accepted with the owner's ten decisions); broken down into `REQ-TRS-REQLINT-002`..`010` (draft), verified by `TC-TRS-REQLINT-001`..`011`.

State: implemented — the rules `W110`–`W118` with `W119` and `E130`–`E132`; the `[reqLint]` table (`validate`, `enable`, `disable` with reasons, the extra word lists, `imported`, `human_waivers`); the `Term` type and the `Glossary` sheet exploded by the walker; `lintWaivers:` with `set … lintWaiver.add`, excluded from the suspect projection, refused to an agent under `human_waivers`; `earsPattern:` with `set … earsPattern=`; the `req-lint` and `glossary` commands; the read-only MCP `req_lint` and `glossary` tools; the editor's diagnostics on the word with the `shall` fix, Define as Term, a disabled waive and term hover; templates, help, explain, docs, the specification (§8.11.7, §8.11.8) and the worked example `examples/requirement-lint/`.

Not done: `[reqLint] validate` is not turned on for this repository's own model (`req-lint` finds nothing past draft here, 28 findings on drafts). The EARS follow-ups (feeding `scaffold-gherkin`, checking `Where …` requirements against the feature model) are out of scope by owner decision 10. Stays `in_progress` until the owner reviews the change and the derived requirements leave draft.
