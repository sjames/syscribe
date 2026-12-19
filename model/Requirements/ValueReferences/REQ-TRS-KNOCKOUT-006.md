---
type: Requirement
id: REQ-TRS-KNOCKOUT-006
name: "The knockout command grades each subject, brackets the flip and gates on a score"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-KNOCKOUT-001]
breakdownAdr: ADR-SYS-KNOCKOUT-001
tags:
  - verification
  - value-references
---

`syscribe knockout [<Elem>.<attr> | <Feature>.<param>]... [--under <package>] [--config <C> | --all-configs] [--detectors …] [--findings] [--rings near|far|all] [--slack] [--min-score <pct>] [--record] [--json]` shall grade each subject and report it (`ADR-SYS-KNOCKOUT-001` rules 5–6, owner decision 7).

## Behavior

- {#grades} **Grades**, best to worst: `killed` (a detector noticed a near-ring probe), `loose` (only far- or knockout-ring probes were noticed), `exported` (nothing noticed, the value reaches the build, I2), `mentioned-only` (nothing noticed or exported, a Requirement or TestCase mentions it, I1), `unnoticed`, `not-screened` (with the reason).
- {#detail} **Detail.** Each graded subject lists the detectors that noticed it, by kind (`constraint`, `budget`, `parameterConstraint`, `scenario`, `finding`), with the first probe that flipped each in each direction, and the bracket `[last survived, first killed]` above and below the value. Indicators are listed under every grade.
- {#slack} **Slack.** `--slack` refines each bracket by bisection to the written precision (one unit of the last written digit), at most 20 runs per direction, and reports the value at which a check first flips.
- {#rings} **Rings.** `--rings near|far|all` screens up to that ring (default `all`).
- {#score} **Score.** (`killed` + `loose`) / (counted subjects − `not-screened`), over the counted population of `REQ-TRS-KNOCKOUT-002`; 100 % when nothing is counted. With `[references] knockout_ring = "near"` in `.syscribe.toml`, `loose` does not count (owner decision 7); a value other than `near` or `all` is reported as a malformed `[references]` entry (`W094`) and the default applies.
- {#arguments} **Arguments.** Each argument resolves like `refs <Elem>.<attr>` (`value_refs::resolve_element`); a `FeatureDef` id or qualified name names a feature parameter. An ambiguous or unresolved name is a usage error that lists the candidates.
- {#output} **Output.** The text report has one row per subject, survivors (`unnoticed`, `mentioned-only`) first with their copies. `--json` gives `{lens, subjects:[{subject, holder, file, value, unit, grade, counted, probes:[{ring, value, noticedBy}], detectors, indicators, bracket}], baselineFailing, score}`.
- {#exit} **Exit status.** 0 done; 1 usage error or an unreadable record; 2 when the score is below `--min-score`.
- {#read-only} **Read-only.** The command never writes a model file; `--record` (`REQ-TRS-KNOCKOUT-008`) is its only write.

## Documentation

`syscribe help knockout`, `help tasks`, the knockout guide, the CLI reference.
