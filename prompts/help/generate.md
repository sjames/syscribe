# generate — run a generator plugin: write files from the model and check them for drift

## SYNOPSIS
    syscribe -m <root> generate <alias> [--config <C> [--stage <S>]] [--out <dir>] [--dry-run]
    syscribe -m <root> generate <alias> --check [--config <C>] [--stage <S>] [--out <dir>]
    syscribe -m <root> generate <alias> --print-request [--config <C> [--stage <S>]] [--out <dir>]

## DESCRIPTION
A generator turns model elements into files — interface stubs, glue code, ARXML — with an external
program, so no generator lives in the core (GH #373, `ADR-SYS-GEN-001`). It is a stdio plugin like
the foreign-format and results plugins, declared in `.syscribe.toml` with `kind = "generator"`:

    [plugins.aidl-stub]
    kind = "generator"
    command = "python3"                # PATH name, or a path relative to the model root
    args = ["../aidl_stub.py", "--root", "Interfaces"]
    timeout_ms = 10000                 # wall-clock kill; default 10000
    out = "../generated/aidl"          # default output directory, relative to the model root
                                       # (default generated/<alias>)
    validate = false                   # true: drift recorded in the manifest is W554 in `validate`

    [plugins.aidl-stub.options]        # optional: passed through unread as `options`
    package = "com.example.car"        # (any TOML; a date becomes a string). Not for secrets:
                                       # it is stored in the repository.

**Request** (one JSON object on the plugin's stdin): `protocolVersion` (1), `alias`, `modelRoot`
and `outDir` (absolute), `config` (when given), `exportSchemaVersion`, `elements` (the element
objects of `export --resolved`: `qname`, `id`, `type`, `name`, `frontmatter`, `body`, `computed`,
…; projected onto the configuration with `--config`), `effectiveParameters` and `variability`
(with `--config`) and `options` (when the entry has an options table). The published JSON Schemas
are `syscribe schema generator-request` and `generator-response` (derived from the Rust types;
`ADR-SYS-GEN-002`).

**`variability`** is the Configuration's whole resolved variability contract — the same one
`params export` writes a stage-filtered view of — so a generator formats values and never
resolves them (GH #592): `configuration`, `derivedFrom` (its ancestors), `stage`, `stages` (the
vocabulary with each `binder`), `contractHash`, and every `features[]` entry (id, qualified name,
name, description, `extRef`, parent, `groupKind`, `mandatory`, `isAbstract`, `requires`,
`excludes`, `window`, `state`, `open`, `source`, `decidedBy`, `stage`, and `gates`: the inline
entries `Elem.path` the feature gates), every `parameters[]` entry
(owning feature, type, unit, range, `enumValues`, `default`, `fallback`, `required`, `fixed`,
`derivedFrom`, `window`, `value`, `open`, `source`, `decidedBy`, `stage`, `consumedBy`, and
`consumedByEntries`: the entries bound to it; both omitted when empty) and every
`constraints[]` entry (`expression`, `appliesWhen`, `applies`, `severity`, `state`). Nothing is
filtered: compile-only items and the parameters of a feature that is off are sent too.
`guards[]` (GH #620, schema 2.1; omitted when empty) lists the rules the open items can still
break, which the running system has to check — the same set as `residual --json` `breakable[]`:
`id` (the constraint id, or `rule:<kind>:<FEAT-id>[:<FEAT-id>]`), `kind`, `severity`, `status`
(`breakable`/`unknown`), `items` (the open features and parameters it reads), `checkAt` (the
stages at which one can still be bound), `expr`, `reason` and `example`. `expr` is the rule as a
JSON tree over open items only (`feature`, `param`, `lit`, `not`, `and`, `or`, `implies`,
`count`, `cmp`, `arith`, `neg`): closed items substituted and simplified, `appliesWhen:` as an
`implies`, derived parameters inlined, literals in the declared unit; `null` with a `reason` for a
function, calculation call or `if`. `params check --json` names the same `guard` id on each finding,
so a generated check can be tested against it; `examples/generators/guards/guard_eval.py` is the
reference evaluator.
- `state` is `selected`, `deselected` or `undecided` — no Configuration of the chain decided the
  feature and a later stage still can (its window reaches a later stage, or `runtime` at runtime).
  A window that closes exactly at the stage is `deselected` and closed. A feature no Configuration
  names is `selected` when a selected child is below it (`source: implied`), and a mandatory one
  takes its parent's state (`source: mandatory`).
- `source` is where the decision came from: `own`, `override`, `inherited`, `subConfiguration`,
  `drives`, `bindTo`, `derived`, `fixed`, `default`, `fallback`, `abstract`, `mandatory` or `implied`. An
  `override` is the Configuration's own entry that replaced a different decision of a
  `derivedFrom:` ancestor; it carries `overrides: {from, was}` (the ancestor and its value), which
  every other entry omits (GH #626; schema 2.0 — 1.0 reported an override as `own`).
  The request does not carry the schema version (`protocolVersion` is the envelope's and stays 1): read it
  from `capabilities --json` (`jsonSchemas.generator-request.version`), or treat `override` like `own`
  and accept both.
- `open` is true when the item's window reaches a later stage or contains `runtime` and no
  Configuration of a stage before `runtime` decided it. A value set by a `runtime`-stage
  Configuration is an initial value and stays open; a fixed or derived parameter, an item with no
  window, and a default or fallback alone never close or open anything. A driven parameter (named by
  a `drives:`, or with a deprecated `bindTo:`) whose driver is bound takes that binding's
  Configuration and stage, so it closes with it. Without a
  stage nothing is undecided or open.

**Response** (one JSON object on its stdout):

    {"files": [{"path": "com/example/IFoo.aidl", "content": "...", "sources": ["Interfaces::IFoo"]}],
     "diagnostics": ["...", {"message": "..."}]}

`path` is relative to the output directory; `sources` lists the ids or qualified names of the
elements the file was generated from; `diagnostics` are printed. The plugin never writes the files
itself: Syscribe does, after checking every path (relative, `/`-separated, no `.`/`..`/empty
segment, no backslash, no duplicate, never the manifest, never through a symbolic link) and every
source (it must name an element that was sent). One bad entry rejects the whole response and
nothing is written. Writes go through the shared write layer: `--dry-run` writes nothing,
`[agents] protected_paths` apply, and `--by`/`--commit` commit what was written. An unchanged
file is not rewritten; a file the previous run recorded and the generator no longer produces is
removed (only such a file, and only a plain one).

**Header.** Every generated file must start with a header naming the generator and its sources,
in the target language's comment style, for example
`// GENERATED by syscribe generate aidl-stub from Interfaces::IFoo — do not edit`.
Writing it is the generator's job. Generated files are never edited by hand: change the model or
the generator and regenerate.

**Manifest.** `<out>/.syscribe-generated.json` records the generation:

    {"schemaVersion": 1, "generator": "aidl-stub", "protocolVersion": 1, "config": null,
     "files": [{"path": "com/example/IFoo.aidl", "contentHash": "blake3:…",
                "sources": [{"ref": "Interfaces::IFoo", "qname": "Interfaces::IFoo",
                             "id": "…", "projectionHash": "blake3:…"}]}]}

`contentHash` is the hash of the bytes written; `projectionHash` is the source element's suspect
projection hash (`suspect accept` uses the same), so an editorial change (`extRef:`, a `status:` promotion, …)
does not make the output stale. `--check` also compares the generator's fresh output, so a
change the projection leaves out (such as `name:`) is still found there. `id` is present when the element has one; a source is looked up
by `id`, then `qname`. There is no timestamp: regenerating an unchanged model changes nothing.

**`--check`** writes nothing and reports, one line each:
- `edited:` a generated file whose content hash differs from the manifest (a hand edit);
- `missing:` a recorded file that is gone, or a file the generator now produces that is not on disk;
- `stale:` a source element that changed (projection hash) or no longer exists, naming it;
- `differs:` a file whose fresh generator output differs from the file on disk;
- `left over:` a recorded file the generator no longer produces;
- `config:` the files were generated for another configuration (or stage).
It runs the generator with the recorded configuration (and `--stage`) unless `--config` (or
`--stage`) is given. The manifest records `stage` only when `--stage` was given.

**`validate`.** With `validate = true` on the entry, `validate` reports the `edited`, `missing`
and `stale` cases as `W554`, read from the manifest alone; it never runs the generator. Projected
validation (`validate --config`) does not report them.

**Trust.** A generator is a plain OS subprocess with your rights — no sandbox, only the
`timeout_ms` kill — the same trust level as every other plugin.

## OPTIONS
    <alias>          The [plugins.<alias>] entry (kind = "generator").
    --config <C>     Generate for a Configuration: the plugin sees the projected model and its
                     resolved `variability`.
    --stage <S>      Take the contract at stage S instead of the Configuration's bindingStage
                     (needs --config, or a recorded one with --check). An unknown stage is an error.
    --print-request  Print the exact request the plugin would read, and nothing else; run nothing
                     and write nothing. Not with --check or --dry-run. For development and fixtures:
                     `generate <alias> --print-request --config C | <your generator>`.
    --out <dir>      Output directory (default: the entry's `out`, else <root>/generated/<alias>).
                     A directory that contains the model is refused.
    --check          Write nothing; exit 2 when the files are stale or were edited.
    --dry-run        Write nothing; print what would be written or removed.

## EXIT CODES
    0  generated (or, with --check, up to date)
    1  an error: E554 (no entry, the command was not found, it exited non-zero, timed out, wrote
       an invalid response, a path or source it returned was refused, or a write was refused),
       E552 (the entry is not a generator), or a usage error (an unknown --stage, --stage
       without a Configuration, --print-request with --check or --dry-run). Nothing is written.
    2  --check found a stale, edited, missing, differing or left-over file

## EXAMPLES
    syscribe -m <root> generate aidl-stub
    syscribe -m <root> generate aidl-stub --dry-run
    syscribe -m <root> generate aidl-stub --check          # in CI
    syscribe -m <root> generate aidl-stub --config CONF-HU-BASE --out build/aidl
    syscribe -m <root> generate aconfig --config CONF-UAV-FLIGHT-001 --stage runtime
    syscribe -m <root> generate aconfig --config CONF-UAV-FLIGHT-001 --print-request

The worked example (needs python3):

    cd examples/generators/aidl-stub && syscribe -m model generate aidl-stub --check
    cd examples/generators/aconfig && syscribe -m model generate aconfig --check   # Android aconfig

## SEE ALSO
    plugins, export, params, residual, schema, suspect, validate; docs/model-guide/generators.md;
    examples/generators/aidl-stub/, examples/generators/aconfig/
