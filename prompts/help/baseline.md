# baseline — release baselines (frozen, git-anchored release snapshots)

## SYNOPSIS
    syscribe -m <root> baseline create --tag <tag> [--name <n>] [--approver <a>]
                                       [--frozen-scope <sel>] [--id <BL-id>]
                                       [--allow-dirty] [--require-reviewed]
                                       [--no-transferred] [--date <YYYY-MM-DD>]
    syscribe -m <root> baseline verify <BL-id> | --all [--detail]
    syscribe -m <root> baseline diff <BL-A> <BL-B> [--detail]
    syscribe -m <root> baseline diff <BL> --current [--detail]
    syscribe -m <root> baseline list
    syscribe -m <root> baseline show <BL-id> [--due]

## DESCRIPTION
A `Baseline` (`BL-*`) is a named, dated, approved, frozen snapshot of a scope of the
model — the artifact an assessor points at. `create` walks the in-scope graph, hashes each
element's full canonical content (BLAKE3), aggregates a **seal**, captures the current git
commit, and writes both the `Baseline` element (`model/Baselines/<id>.md`) and a lean
JSON **manifest** (`<git-root>/baselines/<id>.manifest.json`).

Validation recomputes the in-scope aggregate and compares it to the seal, with
status-graded severity: `released` drift is **E520** (error), `approved` drift **W520**
(warning), `draft` silent, `superseded` skipped. A seal that disagrees with its manifest is
**E521**; an unresolved `supersedes:` is **E522**.

`--tag` names the release; the baseline id defaults to `BL-<tag without a REL- prefix>`
and must match `^BL(-[A-Z0-9]{2,12})+$`, so `--tag REL-2026-07` gives `BL-2026-07` while
`--tag REL-1` fails (give `--id BL-REL-01` or similar). A new baseline is created with status
`draft` (drift is silent until promoted). `create` prints a stderr warning when in-scope trace
links are suspect or unbaselined (see `suspect`).

**Transferred evidence (ADR-SYS-EVXFER-001).** The seal covers model content, never results. With
`[results] transfer` on, the manifest's `readiness` gains `evidenceTransfer: {mode, excluded,
transferredVerdicts?, sources?}`: the mode, and for a `frozenScope.config` baseline how many
transferred records that Configuration's verdicts rest on and their source Configurations.
`--no-transferred` takes the readiness counts with transfer off for this release (`excluded: true`).
With transfer off and no flag the manifest is unchanged.

## SCOPE SELECTOR
`--frozen-scope` (and the `frozenScope:` field) select what is frozen. On the CLI it is a
single string of `;`-separated `key=value` clauses; multi-valued keys take a `,`-list:

    --frozen-scope "package=VehicleSystem::Powertrain;types=Requirement,TestCase;status=approved;tags=safety"

Omitting it ⇒ the whole model. `Baseline` elements are always excluded from a seal.

A `config=<Configuration>` clause freezes a **projected product-line variant**: the model is
first projected to that Configuration (or ad-hoc feature set) — dropping every element
inactive under it — and the remaining filters apply over the variant. Drift-checking and
`verify` re-project, so a change to the variant's active content (or to the Configuration's
selections) is detected. Example: `--frozen-scope "config=CONF-ABS;status=approved"`.

A `closureFrom=<seed>[,<seed>]` clause freezes the **trace closure** of the seeds — a goal or
requirement plus every element transitively connected to it by trace links, in either
direction (the safety case for one goal). Drift-checking recomputes the closure, so any change
within the goal's trace component drifts the baseline. Intended for top-level goals/requirements.
Example: `--frozen-scope "closureFrom=SG-BRAKE-001"`.

## OUTPUT LOCATIONS
By default the element goes to `model/Baselines/<id>.md` and the manifest to
`<git-root>/baselines/<id>.manifest.json`. A `[baselines]` table in `.syscribe.toml`
redirects both:

    [baselines]
    element_dir  = "Releases"    # under the model root (must stay within the model tree)
    manifest_dir = "evidence"    # under the git root (may be anywhere)

The manifest path is self-recorded in the element's `seal`, so `verify` and drift-checking
resolve it wherever it lives.

## GIT
`create` records the current `HEAD` as `gitCommit` and expects a **clean** working tree
(`--allow-dirty` to override). It does **not** create the git tag — tag the release
yourself; `verify` checks that `gitTag` resolves to `gitCommit` when the tag exists.
`--date <YYYY-MM-DD>` sets the baseline's `date:`; by default it is the date of the `HEAD`
commit (outside a git repository there is no default and `date:` is left unset).
`diff --detail` reconstructs field/body changes via `git show` (manifest paths are stored
relative to the git root; older absolute paths still resolve). `verify` reports a
`superseded` baseline as `skipped` and ignores it for the exit code. `diff <BL> --current`
(and `verify <BL> --detail` on drift) list the added / removed / changed elements between the
sealed baseline and the working tree. `show <BL> --due` adds the agenda of the baseline's scope as
of its `date:` (what was overdue, due or expiring at the release; `syscribe help due`), so the
answer is the same on any later day.

## EXAMPLES
    # the bundled models carry no Baseline yet; create one, then compare two
    syscribe -m <root> baseline create --tag REL-2026-07 --approver "J. Roe"
    syscribe -m <root> baseline diff BL-2026-06 BL-2026-07 --detail
    syscribe -m <root> baseline show BL-2026-07
    syscribe -m model/ baseline list
    syscribe -m model/ baseline verify --all
    syscribe -m model/ validate --deny W520   # E520 is already fatal; gate approved drift too

## SEE ALSO
    suspect, validate, trace
