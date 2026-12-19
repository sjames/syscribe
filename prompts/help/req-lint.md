# req-lint — check requirement statements for vague, open-ended and unverifiable wording

## SYNOPSIS
    syscribe -m <root> req-lint [<id|qname|package>...] [--status <s,...>] [--enable <codes>] [--only <codes>] [--show-waived] [--ears] [--json] [--deny <codes>]

## DESCRIPTION
Reads the normative text of every native `Requirement` (the body before its first heading, the
text `W001` reads) and reports the wording ISO/IEC/IEEE 29148 asks a reviewer to question
(GH #586, `ADR-SYS-REQLINT-001`). Deterministic word lists and a sentence splitter: no model,
no network, the same answer every run. Read-only.

The rules read the **obligation sentences**: sentences containing `shall`, `must` or `should`.
Sentences are split per numbered item, per bullet, at a blank line and at `.`/`!`/`?` followed
by a capital, a backtick or `**`. Code, value references `{{…}}`, quoted strings, link
targets, URLs, HTML comments, `{#slug}` anchors and stable ids are not read.

    W110  vague term ("clear", "sufficient", "fast", "optimal", …)          on
    W111  escape or open-ended clause ("if possible", "etc.", "and/or", …)    on
    W112  placeholder (TBD, TBC, "to be confirmed"), anywhere in the text     on
    W113  `must`/`should` as the modal — use `shall`                          on
    W114  two or more `shall` in one sentence (not after "otherwise", "else") opt-in
    W115  a bound with no unit ("at most 100.", "within 500 of the …")        on
    W116  an undefined acronym (not a Term, not expanded "Long Form (ACR)")   opt-in
    W117  a word a Term lists under `avoid:` (or a deprecated Term)           on
    W118  a sentence whose EARS class differs from the declared earsPattern:  on
    W119  a malformed [reqLint] entry or lintWaivers: entry, a stale waiver

A word inside a glossary term (`type: Term`, see `syscribe help glossary`) is not reported by
W110, W111, W115 or W116: define "normal band" as a Term and "normal" is quiet there and
nowhere else. `syscribe explain W110` (…) gives each rule's full text.

Unlike `validate`, `req-lint` checks every status, drafts included: a draft is when an author
wants the feedback. `validate` raises these codes only with `[reqLint] validate = true`, for
statuses past `draft`, as warnings.

## OPTIONS
    <id|qname|package>   lint only these requirements (a package: everything under it)
    --status <s,...>     only requirements with these statuses (e.g. review,approved)
    --enable <codes>     add rules (the opt-in W114, W116) for this run
    --only <codes>       run only these rules
    --show-waived        list waived findings too, with the waiver's reason
    --ears               also classify every obligation sentence by its EARS pattern
                         (ubiquitous, event, state, unwanted, optional, complex, or unclassified)
    --json               JSON: an array of {id, file, line, col, item, code, matched, sentence,
                         message, waived, ears, status}; with --ears an object
                         {findings, sentences, earsCounts}
    --deny <codes>       exit 2 when one of these codes is found (not waived)

## CONFIGURATION
    [reqLint]
    validate = true                    # W110–W119 in validate (non-draft); default false
    enable = ["W114", "W116"]          # the opt-in rules; default none
    disable = { W115 = "our bounds are value references" }   # code → reason (required)
    extra_vague_words = ["high quality"]
    extra_escape_phrases = ["as agreed"]
    imported = false                   # validate lints overlay-imported requirements too
    human_waivers = false              # true: an agent may not write a lintWaivers: entry

## WAIVERS
A finding the author has judged acceptable is waived on the requirement, with a reason:

    lintWaivers:
      - code: W110
        match: suitable           # optional: only this word or phrase
        item: grant-keys          # optional: only this item (anchor or number)
        reason: "IEC 61851 defines a suitable connector"
        by: alice

Write one with `syscribe -m <root> set REQ-X lintWaiver.add code=W110 match=suitable reason="…" --by <you>`.
A waiver that waives nothing is W119 (stale). `lintWaivers:` is editorial: adding one never
makes a link suspect (W090). With `[reqLint] human_waivers = true` an agent's write of a
waiver is refused; a person writes it with `--as-human` or in the file.

## EXIT STATUS
    0  done (findings are reported, not failures)
    1  usage error, or a malformed [reqLint] table
    2  a code given with --deny was found

## EXAMPLES
    syscribe -m examples/requirement-lint/model req-lint
    syscribe -m examples/requirement-lint/model req-lint REQ-PV-006
    syscribe -m examples/requirement-lint/model req-lint --status review,approved --deny W110,W112
    syscribe -m examples/requirement-lint/model req-lint --enable W114 --show-waived --json
    syscribe -m examples/requirement-lint/model req-lint Requirements --ears

## SEE ALSO
    syscribe help glossary, syscribe help Term, syscribe explain W110, docs/model-guide/requirement-lint.md
