# results — retained test runs and run-to-run diffs

## SYNOPSIS
    syscribe -m <root> results runs [--json]
    syscribe -m <root> results failures [--json] [--config <CONF-id>]
    syscribe -m <root> results diff <runA> <runB> [--json] [--fail-on-regression]
    syscribe -m <root> results campaigns [--json]
    syscribe -m <root> results campaigns diff <subject[@config]> [<runA> <runB>] [--json]
    syscribe -m <root> results transfer --config <CONF-id> [--test <TC-id>] [--json]
    syscribe -m <root> results attach --config <CONF-id> [--test <TC-id>]... [--dry-run] [--skip-refused] [--json]

## DESCRIPTION
Retain a run with `syscribe -m <root> ingest-results --run <run-id> <file>`.

`ingest-results` keeps only the latest verdict per function and scenario. With
`--run <id>` it additionally retains that ingest under a run identity in
`.syscribe/results-history.json` (the sidecar `results.json` is unchanged).
Re-ingesting the same run id replaces that run's section of the same kind (the
function-level and the session-log sections are independent); other runs are kept.
Without `--run` nothing is retained.

**Where a run's records live (GH #471).** `results-history.json` is the index: per run its verdict maps, sources,
time and how many records the run holds. A records-like ingest (`--format records`, `robot`, `cucumber`, a results
plugin) also keeps its records, with their measurements, in `.syscribe/runs/<run>.json` (the run id with anything
but letters, digits, `_`, `-` and `.` written `%XX`), globally or per Configuration (`--config`), so `trade-study
--run <id>` can rank an earlier run (see `help trade-study`). A run file keeps the slim record: the key, verdict,
measurements, the hashes it was stamped with and when it finished, not the steps, artefact references, operator
or tool (the sidecar keeps the full record). An ingest rewrites only its own run's file; function-level and
session-log runs write none.

**The history is bounded.** Only the most recently ingested runs keep their records: `[results] keep_run_records`
in `.syscribe.toml` (default 20; `0` keeps none). When an ingest pushes a run past it, that run's file is deleted
and ingest says so; the run stays in the index with its verdicts, so `results runs` shows `records dropped` and
`results diff` still compares it. A run the ingest touched always counts as newest. `results runs` lists each
run's record count; to restore a dropped run, raise the setting and re-ingest it. The index is the source of
truth: a file in `runs/` it does not list is ignored, and one it lists that is gone is reported missing.

**Moving the run files.** `[results] runs_dir` in `.syscribe.toml` (relative to the model root, or absolute) puts the
run files elsewhere than `.syscribe/runs`; the index stays in `.syscribe/`. It may not be the model root or
`.syscribe` itself. The agent policy treats a moved directory as part of the evidence sidecar (see `help policy`,
"Moving the run records"); protecting it is a `protected_paths` entry of its own. Moving it later means moving the
existing files.

`results failures` lists the failing, skipped and flaky functions of the latest
ingest with the retained JUnit `message` and `time` (passing cases keep no detail). With
per-configuration evidence (`ingest-results --config`) it lists every configuration's
failures as `<function> @ <config>`, or one configuration's effective results under `--config`.

`results runs` lists the retained runs, oldest first. `results diff A B` compares
two runs per test:

- **Regressions** — failing in B and not failing in A (including tests new in B)
- **Fixed** — failing in A, passing in B
- **Still failing** — failing in both
- **Other changes** — any other difference, including tests that dropped out of B

`--fail-on-regression` exits 1 when there is a regression or a failing test vanished
or was skipped in B (CI gate). Only the sections (function-level, session-log) that
both runs hold are compared. Run ids must be non-empty and not start with `-`. An unknown
run id exits 1.

**`--results-as-of <run>`** is a global option (like `-m`, anywhere on the command line): the
evidence-reading commands (`matrix`, `trace`, `testplan`, `safety-case`, `audit`, `validate`, …)
then use that retained run's verdicts instead of the latest sidecar, e.g.
`syscribe -m model validate --results-as-of SW-0.9.0-rc3`. An unknown run exits 1 and lists
the retained ones. Class-qualified JUnit keys are not retained, so a qualified reference resolves
through its leaf name, and a retained run keeps no failure messages. Nothing on disk changes.
Not applied: `mcp`, `lsp` and `ingest-results` refuse the option; the derived safety/traceability
diagrams and the commands that write the model (`set`, `aw`, `baseline` seal) still read the latest
sidecar; an explicit `validate --results <file>` wins over the lens.

`trace` and `safety-case` show the retained message and time of a failing verifier ("Failing tests" / "Failure details").

## EVIDENCE TRANSFER
Evidence transfer across variants (`ADR-SYS-EVXFER-001`) lets a record ingested for one Configuration
(`ingest-results --config CONF-A`) count for another, CONF-B, when the TestCase's verification slice
hashes identically in both products. It is opt-in: `[results] transfer = "off" | "report" | "credit"`
in `.syscribe.toml` (default `off`, every reader exactly as before).

- `report` shows transferred verdicts everywhere and gives a transferred pass no coverage credit;
  `credit` counts it, provided the source record carries `provenance.build.commit` (and
  `provenance.environment` when the TestCase or a plan of it has `runsOn:`).
- A transferred `fail`, `flaky` or `inconclusive` always counts. `blocked`, `not-run`, `ignored` and
  `waived` records never transfer. A direct record of CONF-B with the same key always wins.
- Refused: no slice recorded (an older or global record), a staged Configuration with open features,
  a TestCase not in CONF-B's projection, `transferable: false` on the TestCase, an integrity level
  above `[results] transfer_max_asil` / `transfer_max_sil` / `transfer_max_dal` (default `C` / `3` /
  `B`, so ASIL D, SIL 4 and DAL A are refused), or a slice that differs.
- Several sources: the worst verdict, every source listed. Transfer is computed when read and never
  written, so a model edit that breaks the equality removes it on the next read.
- Global records (no `--config`) never transfer; see GLOBAL EVIDENCE below.

Readers mark it: `trace` `TC-X [pass, transferred from CONF-A]` (`[unknown, transferred pass from
CONF-A not credited: <reason>]` without credit), `matrix` `passing*` (`✓*`, with a footnote), `show
<TestCase>` the verdict per Configuration, `testplan`, `requirement-coverage`, `results failures`
(`<test> @ CONF-B (transferred from CONF-A)`) and `W615`; JSON carries `transferredFrom` and `direct:
false`. `validate` raises `W618` when slice-identical records of two Configurations disagree (pass vs
fail), and `W619` for a malformed setting or `transferable:`.

`results transfer --config <C>` explains it read-only: every record of another Configuration as a
candidate for `C`, `transferred` (credited or not, with the reason) or `refused: <reason>` (naming the
first slice member that differs). `--test <TC>` narrows to one TestCase; `--json` gives `{configuration,
mode, thresholds, candidates[], global[]}`. MCP: `results_transfer {config, test?}`. A baseline manifest
discloses what its readiness rests on (`help baseline`, `--no-transferred`).

## GLOBAL EVIDENCE
Evidence ingested without `--config` is global: it names no product (`ADR-SYS-EVXFER-002`). With transfer `off`
it counts for every Configuration, as always. With `report` or `credit`, a global `pass` or `waived` verdict of a
TestCase counts for a Configuration only when the TestCase's verification slice is the same in every complete
Configuration that contains it; otherwise it is **withheld**: shown, never counted. All three global sections are
checked (function-level through `testFunctions:`, session-log, records); failure verdicts always count; a staged
Configuration takes only an invariant pass equal to its own slice. Readers show `TC-X [unknown; global pass
withheld: slice varies (<member>)]` (`trace`, `testplan`, `show`, `results failures`, `W615`, LSP hover), `matrix
--json` `globalWithheld: true`, and `results transfer --config <C>` lists each global result under `global` as
`counted` or `withheld: <reason>`. `validate` raises `W620` once per non-draft TestCase whose global pass is
withheld (`explain W620`), and `W618` also compares a counted global record with a direct one.

`ingest-results` without `--config` in a model with two or more complete Configurations prints one `notice:` line
on stderr with the number of matched TestCases whose slice varies (not a finding; exit status unchanged).

`results attach --config <C> [--test <TC>]...` moves the global evidence of the named TestCases (all with global
evidence by default) into `C`'s section as if it had been ingested with `--config C`: records are stamped with
their slice in `C`; function-level and session-log verdicts move with their keys. Refused and listed: a record
`W091` reports stale, a TestCase not in `C`'s projection, a function another TestCase not being moved also names,
a key `C` already holds. Any refusal writes nothing (exit 1) unless `--skip-refused`. `--dry-run` lists what would
move; `--json` gives `{configuration, dryRun, moved[], refused[]}`. The alternative is to re-ingest the report
(`records_meta.source` names it) with `--config`.

## SEE ALSO
    ingest-results, audit, matrix, baseline

## FAULT-INJECTION CAMPAIGNS
`results campaigns` lists the campaigns `inject --record` kept, per subject (and `@config`), latest first, with the
composite hash and the survived/defeated counts. `results campaigns diff <subject[@config]>` compares the two latest
records (or the two named runs; `(unnamed)` is the run recorded without `--run`): the sets whose verdict changed, sets
only one of them ran, and whether the composite or the invariants changed. An unreadable `.syscribe/campaigns.json` is
an error (exit 1).
