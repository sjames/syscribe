# coverage — roll test coverage up the derivation tree

## SYNOPSIS
    syscribe -m <root> coverage [--repos] [--json]
    syscribe -m <root> coverage tree <req> [--plan <TP-id>] [--config <id>] [--json]

## DESCRIPTION
Bare `coverage` prints the model-wide summary: the number of verified
requirements, the unverified leaf requirements, the leaves with only draft
TestCases, the parents without an integration-level (L3-L5) TestCase, and the
active TestCases that no PlanningItem's `evidence: - ref:` names — unplanned
tests (GH #456 — the
set `W319` warns about when `[planning] require_testcase_evidence = true`;
listed whether or not that gate is on). `--json` prints the same document the
MCP `coverage` tool returns: `verifiedCount`, `unverifiedLeaves`, `planned`,
`parentsMissingIntegrationTest`, `testCasesWithoutPlanningEvidence` (each entry
`{qname, id, name}`).

    syscribe -m model/ coverage --json | jq '.testCasesWithoutPlanningEvidence[].id'

`coverage --repos` (GH #543, multi-repo composition) adds every peer requirement of a `[repos]` model that a local
element references through `verifies:`, `satisfies:`, `derivedFrom:` or `refines:` (or a `links:` type extending one
of them), judged exactly as a local requirement on local evidence only: the local TestCases verifying it and its
derived children among the local requirements. It is a parent when it has derived children in its own peer model or
locally. Each is tagged `[repo <alias>]` in the sections it falls in and listed, with its state (`verified`, `planned`,
`unverified`, `na`, `missing-integration-test`), under *Peer requirements referenced by local elements*; the JSON adds
`"repo"` to those entries and a `peerRequirements` list (`{qname, id, name, repo, state}`). A peer requirement nothing
local references is not added. Without `--repos` the summary is unchanged, and `validate` never changes.

`coverage tree` shows how well a requirement and everything derived below it
(`derivedFrom:` children, recursively) is verified. Computed on the fly, never
stored.

A **leaf** is `verified` (an active verifying TestCase), `planned` (only draft
TestCases) or `uncovered`; this is the same classifier `matrix` and the
coverage report use. A **parent** aggregates its leaf descendants
(`leaves <active>/<total> active, <n> planned`) and reports the number of
direct *active* verifying TestCases (a draft test is intent, not evidence). Leaves
are counted once however many paths reach them. Leaves that apply in no configuration are left out
of the counts.

Verdict glyphs: `●` all leaves verified and the node has a direct test (a leaf:
verified); `○` nothing verified, planned or direct; `·` nothing applies in any
configuration; `◐` anything between —
including a parent whose leaves are all verified but which has no direct
integration/acceptance test, because roll-up never replaces a requirement's own
test.

    ◐ REQ-A-001  leaves 1/3 active, 1 planned | direct tests 0 [approved]
      ● REQ-A-002  verified | direct tests 1 [approved]
      ◐ REQ-A-003  planned | direct tests 0 [approved]
      ○ REQ-A-004  uncovered | direct tests 0 [approved]

`--plan TP-X` evaluates the tree on the test-plan lens: only the plan's in-scope
requirements and effective TestCases exist, so a test outside the plan does not
count and a requirement outside it is absent (a root outside the plan exits 1,
naming the lens). `--config <id>` projects the model onto a Configuration first;
both compose, plan first. Without them leaves are classified over the whole model.

## POLICY (`[coverage]` in `.syscribe.toml`)
How a parent is judged complete is a policy, `both` by default:

    [coverage]
    default = "both"             # direct | rollup | both
    [[coverage.rule]]            # first matching rule wins; selectors are ANDed
    asil = ["A","B","C","D"]     # also cal = ["CAL1".."CAL4"], sil = ["QM", 1, ...]
    parent_rule = "both"
    [[coverage.rule]]
    reqClass = "stakeholder"     # also requirementKind = ["process"], status = ["approved"], tag = ["function"] (any of)
                                 # stereotype = ["Optional", "Safety where integrity >= 2"]  (any of; a specialisation counts)
    parent_rule = "rollup"

A requirement without the field never matches a requirementKind/status selector;
unknown values are errors. A status rule that reaches a rated requirement when it
moves to that status becomes a configuration error then.

`direct`: a direct active test is enough. `rollup`: every leaf below verified.
`both`: a direct test and every leaf. A rule that loosens an integrity-rated
requirement (ASIL A-D, CAL1-4, SIL >= 1) is a configuration error — the command
names the requirement and exits 1 — as are invalid values and unknown selectors.
The applied rule is printed on each parent line, `(rule: <rule>)`, and carried
in `--json` as `rule`.

`validate` applies the same policy to `W305` (which names the rule applied; under `rollup` a
parent whose every leaf has an active verifying test is accepted) and reports an invalid table or a
loosened integrity-rated parent as `E898`.

## OPTIONS
    --repos          bare `coverage`: add the peer requirements local elements reference (see DESCRIPTION)
    --plan <TP-id>   evaluate on the test-plan lens (see DESCRIPTION)
    --config <id>    project onto a Configuration first (see DESCRIPTION)
    --json     bare `coverage`: the summary as JSON; `coverage tree`: the same tree as JSON (leavesActive/leavesPlanned/leavesUncovered,
               directTests, verdict = complete|partial|none|na, glyph, children)

Exit 0 · 1 when `<req>` does not resolve to a requirement or an argument other than `--json`/`--repos` is given
without `tree` (`--repos` with `tree` is a usage error too).

## SEE ALSO
    matrix, trace, audit
