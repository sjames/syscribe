# link-review — how each trace link was asserted, and who reviewed it

## SYNOPSIS
    syscribe -m <root> link-review list [--all] [--state <s>] [--method <m>] [--json]
    syscribe -m <root> link-review record <source> <target> [--method <m>] [--note <text>] [--by <who>]
    syscribe -m <root> link-review accept <source> <target> --by <name> --as-human
    syscribe -m <root> link-review export [--all] [--kind <k>] [--out <file>]
    syscribe -m <root> link-review ingest <verdicts.json>

## DESCRIPTION
A `satisfies:` or `verifies:` an agent guessed looks like one an engineer reviewed. The element that
holds a link may record the difference in `linkProvenance:`, a map keyed by the target exactly as
written on the link:

    linkProvenance:
      REQ-BRK-001:
        method: agent                 # manual | agent | imported | inferred | unknown
        by: agent-7
        date: 2026-12-16
        check: {by: trace-checker, verdict: confirmed, confidence: 0.93}
        reviewedBy: alice
        reviewedAt: 2026-12-17

Each link is then in one state:

    rejected       an external check rejected it and no person has reviewed it
    unreviewed     `agent` or `inferred`, and no person has reviewed it
    unattributed   no entry, or `method: unknown`
    asserted       `manual` or `imported`; no review needed
    reviewed       a person reviewed it

Entries alone change no coverage. With `[traceability] require_reviewed_links = true` in
`.syscribe.toml`, a rejected or unreviewed link gives no credit to `W002`, `W003`, `W300`, `W305`,
`W306`, the parent roll-up and `W310`, and the finding names the links it did not count. Add
`unattributed_links = "uncounted"` to withhold credit from unattributed links too. Reports that list
links (`trace`, `matrix`, `coverage`) still list every link; `trace` marks these `[unreviewed]` or
`[rejected]`.

A review is a person's: an agent (`--by` without `--as-human`, or any MCP client) may not write
`reviewedBy`, nor drop or relabel an entry that still needs review.

An element without a file of its own — a `foreignFormat:` plugin's, an `annotationFormat:` package's,
a `sysmlSubmodel: true` package's, or a `featureTree:` entry — keeps its entries on its anchor (the
package `_index.md`, or the `FeatureModel` sheet) under `elementLinkProvenance:`, keyed by its
qualified name (GH #575). `record`, `accept` and `ingest` write there; the source file is never
written:

    elementLinkProvenance:
      "Firmware::Ctl":
        REQ-AN-001: {method: agent, by: agent-7, reviewedBy: alice, reviewedAt: 2026-12-17}

A review written in such an element's own source (an annotation comment block, plugin output) does
not count (`W331`), and an agent may not write one under `elementLinkProvenance:` either. The key on
any other element is `W047`; an entry for a qualified name the anchor no longer produces is `W097`.

## COMMANDS
    list
        The links needing attention (rejected, unreviewed), with a count per state. Read-only.
        --all            every link
        --state <s>      only links in this state
        --method <m>     only links asserted this way
        --json           {schemaVersion, counts, links: [{source, sourceQname, target, kind, state, provenance}]}

    record <source> <target>
        Say how a link was asserted. --method defaults to `agent` for an agent and `manual` otherwise.
        Changing the method starts a new entry: an earlier check or review was of the old assertion.
        With `require_reviewed_links` on, `set <x> satisfies.add <req> --by <agent>` records this itself.

    accept <source> <target> --by <name> --as-human
        Record a person's review, and baseline the target as `suspect accept` does, so a later change
        to it raises W090. Refused when the reviewer matches `[agents] actors` or asserted the link.

    export
        Candidate links for an external validator, such as a language model: the text, type, name and
        content `hash` of both ends. By default the links nobody vouches for (rejected, unreviewed,
        unattributed); --all for every link, --kind for one link kind. Syscribe itself calls no model.

    ingest <verdicts.json>
        Read verdicts back as each link's `check`: a JSON array of
        {source, target, verdict, by, sourceHash, targetHash, date?, confidence?, rationale?} with
        `verdict` `confirmed`, `rejected` or `uncertain` and the two hashes as exported. A malformed
        verdict, one on a link the model does not have, or one on text that has since changed rejects
        the whole file and nothing is written. A confirmation is not a review and adds no credit.

<source> and <target> may be a stable id or a qualified name. `--dry-run`, `--commit` and `--reason`
work as on every writing command.

## VALIDATION
    E332   `linkProvenance:` or an entry is malformed
    W330   an entry for a target the element does not link to
    W331   a review that does not count: the reviewer is an agent, or asserted the link
    W332   a check rejected the link and no person has reviewed it

## EXAMPLES
    syscribe -m model/ link-review list
    syscribe -m model/ link-review record TC-UAV-SAFE-001 REQ-UAV-SAFE-001 --method inferred --note "name match" --by agent-7 --dry-run
    syscribe -m model/ link-review export --kind verifies --out candidates.json
    syscribe -m <root> link-review ingest verdicts.json --by trace-checker
    syscribe -m model/ link-review accept TC-UAV-SAFE-001 REQ-UAV-SAFE-001 --by alice --as-human --dry-run

## EXIT CODES
    0  done
    1  a usage error, an unresolved link, a refused review, or a rejected verdict file

## SEE ALSO
    suspect, trace, set, policy, validate
