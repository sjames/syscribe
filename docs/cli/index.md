# CLI Reference

The `syscribe` binary is a command-line tool for validating, browsing, and querying Syscribe models. Most examples on this page use the **Engine ECU** demo model (`model_auto/`); where a section uses another model (for example `model_gti/` for the executable-evidence and safety-analysis commands, or `model/` for the UAV demo) the example says so. Example output is abridged: long tables are trimmed, but column headers and values are real.

## Starting a model (`init`)

```bash
syscribe init                                   # in the project root: creates model/
syscribe init --agent-policy --agent-guide AGENTS.md
syscribe init my-project --name RateLimiter --dry-run
syscribe init --agent-policy --harness claude-code --harness cursor
syscribe init door --sysml --harness claude-code       # the design as SysML v2 text
```

`syscribe init [<dir>] [--name <name>] [--agent-policy] [--agent-guide <file>]` needs no model and no `-m`. In `<dir>` (default: the current directory, created when absent) it writes `model/_index.md`, the root package (`type: Package`), and `model/.syscribe.toml`, the root marker, so every command run inside `model/` finds the model without `-m`. The result validates with 0 errors and 0 warnings and `syscribe -m model mcp` serves it. No other packages are created. `-m <path>` (without `<dir>`) creates the model at `<path>` instead.

- **Name.** `--name` sets the root package's `name:`. Without it the name comes from the directory: a basic name (`^[A-Za-z_][A-Za-z0-9_]*$`) is kept; otherwise each run of ASCII letters and digits becomes a capitalised word and the words are joined (`my-project` → `MyProject`, `2024 plan` → `_2024Plan`, nothing usable → `Model`), so the model never raises `W042`.
- **Never overwrites.** A non-empty `model/` directory, or a `.syscribe.toml` in `<dir>` or above it, is refused: nothing is written and the exit status is `1`. Running `init` twice therefore changes nothing.
- **`--agent-policy`** (opt-in) appends an `[agents]` table: `require_by = true`, `require_before_done = ["evidence", "validate"]`, `human_only_status = { Requirement = ["approved"], ADR = ["accepted"] }` and `human_only_answers = true` ([agent policy](#the-agent-policy-agents-and-policy)). `syscribe policy` reports it with no ignored entries.
- **`--agent-guide <file>`** writes the agent-guide region of `<file>` (relative to `<dir>`) exactly as `agent-guide --write` does, leaving the rest of an existing file alone.
- **`--harness <h>`** (repeatable: `claude-code`, `agents-md`, `cursor`) writes that agent harness's configuration in `<dir>` exactly as `agent-guide --harness <h> --write` does ([agent harnesses](../model-guide/agent-harnesses.md)); an unknown harness is refused before anything is written.
- **`--sysml`** (opt-in; `--sysml-package <Package>` to name it) also creates a package whose design is SysML v2 text: `model/Design/_index.md` with `sysmlSubmodel: true` and `model/Design/design.sysml` with one documented part definition to replace ([SysML v2 submodels](../model-guide/sysmlv2-submodel.md)). The model validates with no error and two warnings on the starter part (`W104`, `W007`). A package name that is not a basic name is refused before anything is written.
- **`--dry-run`** lists the files that would be written and writes nothing.

After writing, `init` prints the next steps: `validate`, the `claude mcp add syscribe -- <syscribe> -m <model> mcp` line with both absolute paths filled in (printed, never run, because it changes your client's configuration), `agent-guide --write`, the `[agents]` policy, and `check-staged --install-hook`.

---

## Pointing at a model

Every command needs to know where the model root is. Four ways, in priority order:

```bash
# 1. Flag (short or long)
syscribe -m model_auto/ validate
syscribe --model model_auto/ validate

# 2. Environment variable — useful in scripts and CI
export SYSCRIBE_MODEL=model_auto/
syscribe validate

# 3. Auto-discovery — with no flag/env, walk up from the current directory to the
#    nearest ancestor containing a .syscribe.toml, and use that as the model root.
#    Run any command from anywhere inside the model tree:
cd model_auto/System/Software && syscribe validate

# 4. Default — if none of the above, looks for model/ in the current directory
syscribe validate
```

**`.syscribe.toml` as the root marker.** Auto-discovery reuses the existing config file ([repo_root / matchers / remote hook](../format/spec.md)); an **empty** `.syscribe.toml` at the model root is a valid "mark this as the root" file. `syscribe init` writes one. The marker is a locator only — it never changes qualified-name resolution. For CI, prefer the explicit `-m` for reproducibility.

---

## Requiring a newer Syscribe (`[syscribe] requires`, `minVersion`)

```toml
# <model>/.syscribe.toml
[syscribe]
requires = ["planningPriority", "planningAcceptance"]   # model-format capabilities, by name
minVersion = ">=0.67.0"                                  # or "0.67.0"
```

A model that uses newer features loads without complaint in an older syscribe, which ignores the fields it does not know: `validate` passes and `build-config` silently exports fewer variables. Two keys close that, and every command that reads the model, `syscribe-server`, `syscribe mcp` and `syscribe lsp` check both before reading anything (exit `1`):

- **`requires`** names the *model-format capabilities* the model needs (GH #629, `ADR-SYS-CAPS-001`). `syscribe capabilities` lists them under `## Model format` (`modelFormat` in `--json`): each is a name for something a model can write — a field (`planningPriority` = `PlanningItem.priority`), an element type (`requirementLint` = `type: Term`/`Glossary`, `earsPattern:`, `[reqLint]`), a `.syscribe.toml` table (`unitTable` = `[units]`) or a value form (`entryValuePlaceholders` = `{{…}}` in a `features:` `value:`) — with `since`, the release that first reads it (the full list: [Model-Format Capabilities](../reference/capabilities.md)). A syscribe that does not know a listed name refuses the model, naming each missing capability, its own version and build, and a did-you-mean for a misspelt name. A `requires` that is not a list of strings is an error naming the file. This is the precise check: a `-dev` build of `main` that predates a capability refuses the model even though its version satisfies `minVersion`.
- **`minVersion`** is the version floor (GH #496): a syscribe whose core version (pre-release and build metadata ignored, so `0.67.0-dev+9cf454ce` counts as `0.67.0`) is older refuses the model and names both versions; a value that is neither a version nor `>=<version>` is an error. It is the only key a syscribe older than `requires` (0.67.0) reads, so pair the two when the model must also keep older releases out.

Commands that need no model (`--version`, `help`, `spec`, `capabilities`) still run. `syscribe policy` reports both (`minVersion`, `requires` in `--json`), and `capabilities -m <root>` reports them as `modelMinVersion` and `modelRequires`.

`validate` warns **`W329`** when the model (an element, or `.syscribe.toml` itself) uses a capability that `requires` does not list and whose `since` is above `minVersion` — every capability it uses when no `minVersion` is set. The message names the capability, its `since` and what it covers, and advises adding it to `requires`; nothing when the model declares neither key. Gate with `--deny W329`.

Before writing a newer field, a front end or agent checks `syscribe capabilities --json` for the capability name (presence means this build reads it) and, when it writes it, adds the name to `requires`.

`syscribe --version` names the build: `syscribe 0.67.0-dev+9cf454ce` (`.dirty` when built from a modified tree; the bare version when the commit is unknown); `capabilities --json` carries it as `build`. See [Release process](../releases/process.md).

## Getting help

Every command has a detailed man page (synopsis, options, examples, exit codes, see-also), reachable two ways — neither needs a model directory:

```bash
syscribe help              # index of every command with a one-line summary
syscribe help <command>    # the command's full page, e.g. `syscribe help audit`
syscribe <command> --help  # the same page, e.g. `syscribe validate --help` (also -h)
```

`syscribe spec [<section>]` browses the embedded **format** reference (types, fields, validation rules, …); `syscribe --agent-instructions` prints the LLM authoring prompt (`syscribe --agent-instructions magicgrid` prints a dedicated MagicGrid modeling prompt).

`syscribe --version` (also `-V`, or `syscribe version` — also after a model flag, `syscribe -m model/ version`) prints the tool version as `syscribe <semver>` and exits 0 — no model directory required.

**Command routing.** The top-level command line is parsed by a clap router whose subcommand registry is derived from the man-page list, so an **unknown command is rejected** with a clear error and a **non-zero** exit (`error: unrecognized subcommand '<name>'`), independent of whether a model directory is present. Each command's own flags are passed through to it unchanged.

**Usage errors.** Invalid input is never silently replaced by a default. An option value outside its documented set (`impact --direction sideways`, `impact --kinds <unknown>`, `--format xml` on `impact`/`n2`/`behavioral-coverage`/`sbom`/`build-config`, `build-config --all-configs --format <anything but json>`, `export-reqif --scope <unknown>`), a non-integer count (`n2 --depth abc`, `digest --limit x`, …), or an unknown option on any command (`scripts` excepted, which forwards its arguments to user scripts) is a **usage error**: a message on stderr naming the option (and, for an enumerated option, listing its valid values or options), nothing on stdout, exit `1`. The option check runs before the model is loaded. `connectivity` and `follow` are the exceptions — they parse strictly themselves and exit `2` on a usage error (bad `--depth`/`--format`/`--kinds`, an unknown option, a missing argument, or — for `follow` — an unknown link name, whose available names are printed); a missing required argument to `impact` and `review` also exits `2`. An unknown element is exit `1` everywhere. `lint-docs` also parses strictly and exits `1`. Options are spelled `--opt <value>`; the inline `--opt=<value>` form is accepted only where a page documents it (`validate --deny=`/`--max-warnings=`, `--where=`, `lint-docs --deny=`).

---

## Validation

### Full report (`report`)

Running with no subcommand — or the explicit `report` command — prints the full 10-section Markdown validation report: element inventory, requirements matrix, traceability summary, and findings. The report is titled `# <Name> Validation Report` from the model root package's `name:` (the root `_index.md`), or `# Model Validation Report` when there is none.

```
$ syscribe -m model_auto/

...

Warnings (5):

| Code | File | Message |
|---|---|---|
| W803 | model_auto/Security/VR-ENG-002.md | VulnerabilityReport has status: open — ensure it is being tracked and mitigated |
| W030 | model_auto/Security/TARA-ENG-001.md | DamageScenario has impactCategories: safety but no hazardRef — link it to the HazardousEvent/SafetyGoal it endangers (ISO 26262 ⇄ ISO/SAE 21434 co-analysis) |
...
```

### Findings only (`validate`)

`validate` prints just a leading pass/fail summary line followed by the errors and warnings table — useful for quick iteration. The summary line is always present in text mode (even on a clean run — see below), so "did this pass" is answerable from the first line without inferring it from the absence of an `Errors (N):` section.

```
$ syscribe -m model_auto/ validate

0 errors, 5 warnings

Warnings (5):

| Code | File | Message |
|---|---|---|
| W803 | model_auto/Security/VR-ENG-002.md | VulnerabilityReport has status: open — ensure it is being tracked and mitigated |
| W030 | model_auto/Security/TARA-ENG-001.md | DamageScenario has impactCategories: safety but no hazardRef — link it to the HazardousEvent/SafetyGoal it endangers (ISO 26262 ⇄ ISO/SAE 21434 co-analysis) |
| W030 | model_auto/Security/TARA-ENG-001.md | DamageScenario has impactCategories: safety but no hazardRef — link it to the HazardousEvent/SafetyGoal it endangers (ISO 26262 ⇄ ISO/SAE 21434 co-analysis) |
| W030 | model_auto/Security/TARA-ENG-001.md | DamageScenario has impactCategories: safety but no hazardRef — link it to the HazardousEvent/SafetyGoal it endangers (ISO 26262 ⇄ ISO/SAE 21434 co-analysis) |
| W032 | model_auto/Security/TARA-ENG-001.md | CybersecurityGoal 'CSG-ENG-001' declares calLevel CAL3 but its critical-risk threats require at least CAL4 (ISO/SAE 21434 §15.8) |
```

When a gating flag (below) trips the gate, the summary line names which one and ends in `— FAIL`:

```
$ syscribe -m model_auto/ validate --deny W803

0 errors, 5 warnings (1 gated by --deny W803) — FAIL

Warnings (5):
...
```

### Scoped to a single file

Useful when editing one file and you want instant feedback without re-validating the whole model.

```
$ syscribe -m model_auto/ validate --file model_auto/System/Software/SafetyMonitor.md

0 errors, 0 warnings — model is valid.
```

### Machine-readable output

`--json` emits a JSON array of findings — suitable for editor integrations and CI scripts.

```
$ syscribe -m model_auto/ validate --json

[
  {
    "code": "W803",
    "file": "model_auto/Security/VR-ENG-002.md",
    "message": "VulnerabilityReport has status: open — ensure it is being tracked and mitigated",
    "severity": "warning"
  },
  ...
]
```

### CI severity gating

`validate` is a CI gate. By default a model with only warnings exits `0`; the gating flags promote chosen warnings to failures:

| Flag | Effect |
|---|---|
| `--deny <CODES>` | Treat each comma-separated warning code as a gate failure. |
| `--max-warnings <N>` | Fail when the warning count exceeds `N`. |
| `--hints` | Also report informational workflow hints `I910`–`I913` (hand-edited claim, duplicate evidence, status outside the type's vocabulary, a prose Questions section), each naming the command that does it properly. |
| `--new-since <rev>` | Gate and list only findings absent at git revision `<rev>` (see below). |
| `--baseline-file <file>` / `--write-baseline <file>` | The same against a saved list of accepted findings; `--write-baseline` saves the current ones. |
| `--warnings-as-errors` | Treat every warning as a gate failure. |
| `--profile <name>` | Apply a named `[profiles.<name>]` policy from `.syscribe.toml` (see below). |

Exit-code contract: `0` clean · `1` one or more `Error`-severity findings (errors always dominate) · `2` warnings tripped a gate. All four flags compose additively.

**Gating on new findings only** (`--new-since`, `--baseline-file`). A finding is identified by its code, the element it is raised on (stable `id:` else qualified name) and a hash of its message — never by file or line — so moving or renaming a file does not make its findings new; matching is a multiset, so a second copy of an accepted finding is new. Only new findings are listed and gated (exit `1`/`2`/`0` as above, judged over them); the count of pre-existing ones is printed. With `--json` every finding is listed with `"new": true|false`. `--new-since` validates the model exported from `<rev>` with `git archive` (the working tree is untouched); `--config <C>` judges the same variant there; the two sources are mutually exclusive and do not combine with `--all-configs`.

The contract holds in every mode. `validate --config <C>` applies the flags (and `--file`) to the projected variant's findings; `validate --all-configs` evaluates the gate **per variant** (so `--max-warnings N` is a per-variant budget), marks each variant `pass` / `gate` / `error` in its summary (`result` in `--json`), and exits with the worst variant under `1` > `2` > `0`.

A **usage error** — an undefined `--profile`, an unresolvable `--config`, a malformed `--max-warnings` value, an unknown option, an unreadable `--results` file — prints a message to stderr, nothing to stdout, and exits `1`. Exit `2` is reserved for a tripped gate, so a CI job can always read it as "the model is valid but a gate failed".

### Named severity profiles

A **profile** is a reusable gating policy declared in `<model_root>/.syscribe.toml` and selected with `validate --profile <name>`. It promotes the listed warning codes to gating failures — optionally **scoped** to the integrity level / status / tag of the element each finding concerns.

```toml
# .syscribe.toml
[profiles.safety]
promote = ["W002", "W015", "W300"]   # warning codes promoted to gating failures
# OPTIONAL scope — promotion applies only to findings on an element matching ALL fields:
sil    = "4"          # element's silLevel stringifies to "4" OR asilLevel == "4" (as in `list --sil`)
status = "approved"   # element's status:
tag    = "safety"     # element's tags: contains this

[profiles.strict]
promote = ["W300"]    # no scope → every W300 is promoted
```

```
$ syscribe -m model/ validate --profile safety   # exit 2 if any scoped, promoted finding is present
```

Semantics:

- A finding trips the gate when its `code` is in `promote` **and** (the profile has no scope fields **or** the element whose `file_path` equals the finding's file matches **all** the provided scope fields).
- A finding whose file maps to no element is **not** promoted when any scope field is set. With no scope, all findings of the listed codes are promoted.
- `--profile` composes additively with `--deny` / `--max-warnings` / `--warnings-as-errors`.
- An **undefined** profile name (or a missing `.syscribe.toml`) prints an error to stderr and exits `1`.

Multiple profiles may be defined; the `[matchers]` / `[remote]` / `[ids]` tables and `repo_root` key continue to work alongside `[profiles.*]`.

### Stable-ID suffix width (`[ids]`)

Every stable ID (REQ-*, TC-*, TP-*, ADR-*, …) ends in a numeric suffix of **3 to 8 digits** by default. Raise or lower the maximum (minimum is fixed at 3) with:

```toml
# .syscribe.toml
[ids]
max_digits = 8   # default 8; e.g. 12 to allow wider counters, 4 to tighten
check_file_names = false   # true enables W065 (file stem must equal the id)
```

A suffix longer than the cap is error `E023`; a suffix shorter than 3 is `E006`. A reference to an over-long ID still resolves (the defect surfaces on the ID-bearing element, not as a dangling reference).

### Hosted source links (`[links]`)

A `[links]` table maps each **file-backed** element to a **hosted source URL** (GitHub/GitLab/a static site), making generated diagrams and reports link back into the hosted model. The feature is **opt-in and advisory** — it never affects validation findings or exit codes, and is **inert** (output byte-for-byte as before) when `[links]` is absent.

```toml
# .syscribe.toml
[links]
base_url = "https://github.com/<org>/<repo>/blob/main/model"   # the 90% case
# optional escape hatch for hosted HTML / custom refs / anchors:
url_template = "https://github.com/<org>/<repo>/blob/{ref}/model/{path}"
ref = "main"
```

- At least one of `base_url` / `url_template` enables the feature.
- For an element whose path **relative to the model root** is `<path>` (forward-slashed): with `url_template`, the placeholders `{path}` / `{qname}` / `{id}` / `{ref}` are substituted; otherwise the URL is `base_url` (one trailing `/` trimmed) + `/` + `<path>`. Path **segments** are percent-encoded (a space → `%20`); `/` separators are preserved. A **package** resolves to its `_index.md`; an attribute that is only a YAML key in a parent resolves to no URL.

When configured, the URL appears on each surface:

- **SVG** diagrams wrap each element shape in `<a xlink:href href target="_blank" rel="noopener">`.
- **Mermaid** diagrams append `click <nodeId> "<url>" _blank` directives.
- The **Markdown** validation report and the JSON `export` (`url` field) render element references as hosted links.

### Extension scripts (`[scripts]`)

A `[scripts]` table configures the directory of user-authored **Rhai extension scripts** run by the `scripts` command family. Scripts are **tooling, not model content** — they are never parsed as model elements and are **not** run by the built-in `validate` pass (the qualification boundary stays crisp). An absent scripts directory is **not** an error.

```toml
# .syscribe.toml
[scripts]
path = ".syscribe/scripts"   # default; resolved relative to the model root
```

The directory is also the Rhai **module-import root**, so a script can reuse a shared library (`import "lib/helpers" as h;`). Scripts run in a sandboxed, resource-limited, deterministic engine (no filesystem/network/clock/random/env; `eval` disabled; runaway scripts aborted by an operation budget; the only side effect is stdout/stderr text). A script registers a **command** (`register_command`) or a **check** (`register_check`).

| Command | Description |
|---|---|
| `scripts list [--json]` | Enumerate every registered command/check (name, kind, description, source file). |
| `scripts run <command> [--json]` | Invoke a command and print its returned string. Unknown name → non-zero; a check name reports that it is a check. |
| `scripts validate [--deny <codes>] [--max-warnings <n>] [--warnings-as-errors] [--json]` | Run every check; print findings as `<check>/<code>` with the source script. Exit 0 clean / 1 on an error-severity finding / 2 on a tripped gate. Independent of the built-in `validate`. |

```bash
syscribe -m <root> scripts list
syscribe -m <root> scripts run coverage
syscribe -m <root> scripts validate --deny naming/NOASIL
```

See `syscribe help scripts` for the full read-only model API.

### Ingesting executed test results (`ingest-results`)

`context <ref> [--depth N] [--max-bytes N] [--format text|markdown|json]` (GH #435) is one bounded briefing bundle for an element or `PlanningItem`: summary and body, upstream and downstream neighbours to `--depth`, the verifying tests with their latest verdict and the environment they ran on, for a `PlanningItem` its parent, children, `achieves`, evidence, claim and open questions, and the findings on those elements. The output never exceeds `--max-bytes` (default 16000); when it would, the least important items are dropped first and a notice names what was left out. The MCP tool `context` returns the same JSON.

`schema [<name>]` and `capabilities [--json]` (GH #413, #414) are the machine contract for front ends, and need no model. The `--json` forms of `features`, `feature`, `configure`, `residual`, `matrix`, `diff`, `feature-check` and `params check` carry a `schemaVersion` and have a published JSON Schema (`syscribe schema residual`), validated against the real output in CI; a breaking change bumps the version and is recorded in the [JSON contract changelog](../releases/json-contract.md). `capabilities` returns the tool version, the commands and their options, the contracts with their versions, which optional capabilities exist (`stagedConfiguration`, `paramsExport`, `variantDiff`, `coverageMatrix`, `environmentMatrix`, …), the MCP tools and the custom LSP requests; the LSP `initialize` result carries the same document under `capabilities.experimental.syscribe`.

`propagate [--from <Configuration>] [--select <feature>=<bool>]... [--stage <stage>] [--json]` (GH #416) is live propagation for a partial selection: the features forced on, forced off or free, whether the choices can be completed (else which choices clash and the constraints they clash with), the products that remain and one completion, without writing a file. For a Configuration's own selection it equals `configure`; `--stage` defers features bound at another stage. The MCP tool `propagate` and the LSP request `syscribe/propagate` return the same payload (schema `propagate`). The engine is the web configurator's, so a 2,000-feature model stays interactive (`REQ-TRS-FMED-007`).

`explain-feature <feature> [--from <Configuration>] [--select <feature>=<bool>]... [--json]` (GH #417) says why a feature is forced on, forced off, free or in conflict for a partial selection, and what would have to change to select it: the smallest set of choices and constraints (each with kind, label, declaring feature and file) behind the state, the choices any one of which can be dropped, or that the model alone prevents it (as `feature-check --deep` reports for a dead feature). With a Configuration it also lists the parameter constraints that mention the feature. The MCP tool `explain_feature` and the LSP request `syscribe/explainFeature` return the same payload.

`matrix --json` also carries a `gaps` list (GH #424): each cell that needs work with the action to take (`create-test`, `activate-test`, `fix-failing-test`, `decide-binding`, `widen-test`), the tests already linked (id, status, file) and, to create one, the next free test id in the requirement's area. The MCP `coverage_matrix` tool returns it, filtered by `config`.

`children [<node>] [--view containment|configurations] [--offset N] [--limit N] [--json]` (GH #425) returns one tree node's direct children for an explorer: id, type, status, file, package/has-children flags and counters (children, derived children, verifying tests, errors and warnings; a package's are those of its subtree), one page per call with `nextOffset`. `--view configurations` is the Configuration tree along `derivedFrom:` and `subConfigurations:`. The MCP tool `children` and the LSP request `syscribe/children` return the same payload.

`change-impact <element> [--set <field>=<yaml>]... [--param <name> --param-set <field>=<yaml>]... [--json]` (GH #423) says which Configurations a proposed edit to a feature, constraint or parameter range would affect, before it is made. The edit is applied to a candidate copy by the guarded-write engine in dry-run mode, so nothing on disk changes. Per Configuration it reports errors before and after (its variant's findings and its feature-model validity), whether it became invalid or valid, the new and resolved errors and the elements entering or leaving its projection, with the unified diff and the element's file and line. `diff --config A --config B --json` also lists each differing element with its location. The MCP tool `change_impact` and the LSP request `syscribe/changeImpact` return the same payload.

`bind <Configuration> <feature | feature.parameter> <value> [--dry-run] [--json]` (GH #418) writes one `parameterBindings:` value or `features:` selection into a Configuration, checked first: it is previewed on a candidate copy by the guarded-write engine, so the parameter's range, enumeration, unit, stage window and narrowing are the validator's own checks, and a change that adds an error is refused with nothing written. The exception is a configuration-validity error (`E216`–`E220`, `E244`): a selection is often changed in several steps, so that write goes ahead with exit 0, the error is listed, `validityErrors` in the JSON report names the codes, and the text report ends with a note that the Configuration is invalid until the next change (GH #641). A clean change edits only the affected lines. `timeline <Configuration> [--json]` shows the `derivedFrom:` chain root first with what each stage decided, the effective values with their provenance (source and stage) and what is still open. The MCP tools `bind` (previews unless `dry_run` is false) and `timeline`, and the LSP request `syscribe/timeline`, return the same data.

`health [--json]` (GH #428) is one cheap summary for a status bar: error and warning counts, requirements (total, orphan, unverified), stale evidence (suspect links, stale results), the Configurations whose variant fails validation, an overall `status` and, per non-zero metric, the command that lists the detail. The MCP tool `health` and the LSP request `syscribe/health` return the same payload, kept per model version (`cached`). Parameter values files are not registered in the model, so stale ones are not counted.

`new feature|configuration|parameter` (GH #427) scaffolds what an author would otherwise get wrong: a `FeatureDef` with a free derived `FEAT-*` id under a package or group feature; a `Configuration` with a valid `CONF-*` id derived from a base at a real, not-earlier `bindingStage:`; a parameter appended to a feature with type, unit, range or enumeration, default and an ordered binding window. Each is previewed through the guarded-write engine (`--dry-run`) and committed only when it adds no error; the MCP tool `scaffold` previews by default.

`timing [--json]` (GH #429) loads the model and validates it once and reports each phase — load, validate, and every Configuration's projected validation — with the counts, the peak memory and whether the build is debug or release. It is the measurement behind the decision recorded in [incremental validation](../design/incremental-validation.md): the largest model of this project loads and validates in 79 ms in a release build against a 250 ms target, so incremental revalidation is not built; run `timing` on your own model to check.

The language server previews a mutating action before it is made (GH #426): the read-only request `syscribe/preview` (`{action: "bind" | "scaffold", …}`) returns the report with the diff and the findings the change would add or resolve, whether it is commitable, a `WorkspaceEdit` the client can apply and an undo edit, writing nothing; the command `syscribe.apply` commits the same plan through `workspace/executeCommand` only when it adds no error and returns an undo edit.

`matrix --by environment` (GH #437) shows each requirement against each `TestEnvironment`: the verdict of its active verifying tests on that rig, the latest result's build commit and date, and `stale` when the evidence is older than the model (the test or requirement changed since ingest, or the build predates the last git change to either). A `gap` is a rig a test declares in `runsOn:` without a passing result there. The roll-up answers "verified on every declared environment"; `--gaps-only` keeps gap, failing and stale rows; the MCP `coverage_matrix` tool takes `by: "environment"`.

`ingest-results` parses a test runner's output into the results sidecar (`<model_root>/.syscribe/results.json`), which lights up the **executed-evidence** views (`matrix`/`trace`/`testplan`/`safety-case` reflect *passed* vs merely *linked* coverage, and validation can enforce the **W010** "linked test never executed" check).

`--config <CONF-id>` records the ingest as one Configuration's evidence (results stay under that configuration; global verdicts are untouched). A configuration is judged on the global results overlaid with its own — its own verdict wins — by every `matrix` column and, under `--config`, by `validate`, `audit`, `trace`, `safety-case` and `coverage tree`. See `syscribe help ingest-results`.

```bash
syscribe -m model/ ingest-results <file> [--format cargo-json|junit|session-log|records] [--run <id>] [--config <CONF-id>] [--replace] [--strict] [--environment <TE-id>] [--build-commit <sha>] [--operator <name>] [--artefact <file>]... [--utc-offset <Z|+HH:MM>]
```

- **`<file>`** — the results file (required, first positional).
- **`--format cargo-json|junit|session-log|records`** — the input format. `cargo-json`/`junit` are **auto-detected** from the filename when omitted (a `.xml` suffix is JUnit, anything else `cargo test --format json` output); `session-log` and `records` are never inferred and must always be named explicitly.
- **`--format records`** — normalised result records for system, integration and rig tests (verdicts `pass`/`fail`/`blocked`/`not-run`/`inconclusive`/`waived`, unit-checked measurements, provenance: build, `TestEnvironment`, operator, times, artefacts by hash). A malformed record is a hard error and nothing is written. Records are kept per (test case, scenario, environment); an ingest supersedes only its own keys, and **`--replace`** drops the records it does not contain. A record's `testCase` is a TestCase id, qualified name or `extRef` value and is stored under the TestCase's id; an ambiguous key, or one naming a non-TestCase, rejects the file, and a key naming nothing is reported, kept under `unmatched` (listed by `results failures`) and counts as no evidence — **`--strict`** rejects such a file. Each record keeps a hash of its TestCase and the requirements it verifies; a later change raises **`W091`** and `trace` shows `[stale]`. **`--format cucumber`** reads the report of Cucumber's classic `json` formatter (JVM, JS, Ruby; recognised by its shape when `--format` is omitted; the NDJSON message protocol is refused): one record per scenario joined by tag (`@TC-…`, `@extref:…`, feature tags included), `failed`/`ambiguous` steps and failing hooks fail it, `pending`/`undefined`/`skipped` or no steps make it `not-run`, outline rows are `<title> [row N]`, retried attempts fold (a pass after a failure is `flaky`), and embeddings and output are never stored. **`--format robot`** reads a Robot Framework 6 or 7 `output.xml` (also recognised by its `<robot>` root when `--format` is omitted): tests join TestCases by tag (a TestCase id, or `extref:<value>`), a test named like a `Scenario:` is recorded against it, `FAIL` under a failed parent setup is `blocked`, several tests of one TestCase fold into one record (worst verdict), untagged tests are reported as unmatched. Robot's times carry no zone: `--utc-offset` states it. **`--operator`** and **`--artefact <file>`** (referenced by hash, never copied) apply to the record formats and Robot. **`--format plugin:<alias>`** converts any other report with an external program (`[plugins.<alias>]`, `kind = "results"`, request and response over stdio) and then behaves as `records`; failures are `E553`, nothing is written (see [stdio plugins](../model-guide/stdio-plugins.md)). **`--build-commit <sha>`** fills the commit for records that have none. **`--environment <TE-id>`** names the rig for every record that names none; results are kept per rig and a `TestPlan` with `runsOn:` judges only the rigs it lists (all must pass; `W615` names the missing or failing `<test> @ <rig>`). A `waived` record needs a rationale and shows as `[waived]`, never as a pass. See `syscribe help ingest-results` and the example in `examples/results-records/`.

Each parsed function maps to a `testFunctions[].function` so an active `TestCase` rolls up to a `Pass`/`Fail`/`Unknown` verdict. `--format session-log` (issue #113) is the manual/exploratory-verification counterpart: a JSON array of per-**Gherkin-scenario** records (`{testCase, scenario, steps, result, timestamp}`) for a session run against a live system rather than a `#[test]` function — the only path today that gives a TestCase with **no** `testFunctions:` (the norm for a manually-verified one) a machine-checkable verdict at all, instead of unverifiable prose. A record's `scenario` must match a `Scenario:`/`Scenario Outline:` title in that TestCase's body; `steps` must be present and non-empty. Unlike `cargo-json`/`junit`'s tolerant line-skipping, a malformed `session-log` record (empty `testCase`/`scenario`/`steps`, or an unrecognized `result`) is a hard parse error — nothing is written, the existing sidecar is untouched.

Once the sidecar exists, the coverage views fold it in automatically; pass `--linked-only` on a consuming command to ignore it for one run. `validate --results <file>` performs the same ingest for a single run *without* writing the sidecar.

### Label field: `name` is the universal label (E025; E024 retired)

**`name` is the single human-readable label on every element type** — id-identified and name-identified alike. There is no longer a per-identity-class split.

- **Id-identified types** (`Requirement`, `TestCase`, `TestPlan`, `Configuration`, `ADR`, and the safety/security types — identity is a stable `id`) label via **`name`** (free prose — spaces/punctuation allowed; `W042` does not apply), which is **required** on them.
- **Name-identified types** (all SysML structural types, `Package`, `Diagram`, `FeatureDef` — identity is the `name`/path) label via **`name`**, which is also the identity segment and must be a basic name (`W042`).
- **`title` is removed.** Declaring `title:` on any element is error **`E025`** ("rename it to `name`"). Error **`E024`** (formerly: `name:` on an id-identified type) is **retired**.

`FeatureDef` also carries a **mandatory** `FEAT-*` `id` (a feature with no `id` is `E201`); it labels via `name`. These errors exit `1`.

---

## Browsing the model

### List root packages (`ls`)

```
$ syscribe -m model_auto/ ls

# (root)

| Name | Qualified Name | Type |
|---|---|---|
| Allocations | Allocations | Package |
| Decisions | Decisions | Package |
| Diagrams | Diagrams | Package |
| Requirements | Requirements | Package |
| Safety | Safety | Package |
| Security | Security | Package |
| System | System | Package |
| Vehicle | Vehicle | Package |
| Verification | Verification | Package |

9 element(s)
```

### List a namespace

```
$ syscribe -m model_auto/ ls System::Software

# System::Software

| Name | Qualified Name | Type |
|---|---|---|
| BootSequence | System::Software::BootSequence | ActionDef |
| CANSecurityModule | System::Software::CANSecurityModule | PartDef |
| DiagnosticSecurityLayer | System::Software::DiagnosticSecurityLayer | PartDef |
| EngineStallMonitor | System::Software::EngineStallMonitor | PartDef |
| FuelControl | System::Software::FuelControl | PartDef |
| SafetyMonitor | System::Software::SafetyMonitor | PartDef |
| SecureBootManager | System::Software::SecureBootManager | PartDef |
| ThrottleControl | System::Software::ThrottleControl | PartDef |

8 element(s)
```

### Recursive tree (`tree`)

```
$ syscribe -m model_auto/ tree System::Software

System::Software
├── BootSequence [ActionDef]
├── CANSecurityModule [PartDef]
├── DiagnosticSecurityLayer [PartDef]
├── EngineStallMonitor [PartDef]
├── FuelControl [PartDef]
├── SafetyMonitor [PartDef]
├── SecureBootManager [PartDef]
└── ThrottleControl [PartDef]
    └── canOut [Port]
```

### Show an element (`show`)

`show` prints an element's fields, features, and documentation body.

```
$ syscribe -m model_auto/ show System::Software::SafetyMonitor

# System::Software::SafetyMonitor

| Field | Value |
|---|---|
| **type** | PartDef |
| **file** | model_auto/System/Software/SafetyMonitor.md |
| **domain** | software |
| **ASIL** | D |
| **satisfies** | REQ-ENG-SAFE-001, REQ-ENG-SAFE-004, REQ-ENG-SAFE-005 |

## Features

| Name | Type | typedBy | Multiplicity | Direction | Value | When |
|---|---|---|---|---|---|---|
| monitorCycleMs | — | ScalarValues::Integer | 1 | — | — | — |
| tpsDivergenceThresholdPct | — | ScalarValues::Real | 1 | — | — | — |

## Documentation

Safety monitoring software component (ASIL D). Supervises all safety-relevant
inputs and function outputs...

Related:
  syscribe impact         System::Software::SafetyMonitor      downstream/upstream change impact
  syscribe connectivity   System::Software::SafetyMonitor      connection-graph subgraph
  syscribe n2             System::Software::SafetyMonitor      N² interface matrix
  syscribe refs           System::Software::SafetyMonitor      inbound references
```

`Value` is an entry's `value:` (else `default:`) with its unit and `When` its own `appliesWhen:`: each
alternative of a value that differs between products is its own row, and a value bound to a feature
parameter shows its placeholder (GH #601). `show <elem> --config <C>` shows the element as projected onto
Configuration C (gated entries reduced, bound values substituted); `contentHash` stays the base file's.

The trailing "Related:" footer (suppress with `--no-related`) suggests the type-appropriate
traceability follow-up commands — `trace`/`who-verifies`/`impact`/`refs` for a `Requirement`
instead of the architecture set shown above (see [Full traceability slice](#traceability)).

### Element-type inventory

`types` lists every element `type:` present in the model with a count; `untyped` lists elements with no `type:` set (a quick way to catch frontmatter that failed to declare its kind).

```bash
syscribe -m model/ types       # e.g. PartDef 24, Requirement 14, TestCase 11, ...
syscribe -m model/ untyped     # elements missing a type: field
```

### Export the whole graph

`export` serialises the resolved model graph as one structured JSON document on stdout — the machine-readable form of the whole model, for downstream tooling.

```bash
syscribe -m model/ export             # single JSON document (default)
syscribe -m model/ export --ndjson    # newline-delimited: one element per line
syscribe -m model/ export --config CONF-X   # projected onto a configuration variant
syscribe -m model/ export --resolved --config CONF-X   # input for a document generator
```

`--ndjson` streams one element per line; the `--config` lens projects the export onto a single variant. A `Connection`/`Interface` record also carries `source`, `target` and `ends` (every end, with its `end` role when named) beside its `typedBy`, so a tool can read a connection's kind and endpoints from one record.

`--resolved` adds what a document generator would otherwise re-derive from the files, so a report can be built from one call with no access to the model directory:

- `body` on every element: the Markdown body `raw`, and `rendered` with each value reference `{{Elem.attr}}` replaced by its value and unit.
- `computed.satisfiedBy` on a requirement and `computed.citedBy` (`[{by, ref}]`) on any element another body cites, by item (`REQ-X#slug`) or question (`PI-X#Q1`).
- `questions` and `openQuestions` on a `PlanningItem`.
- `effectiveParameters` on each `Configuration`: one row per parameter with `value`, `unit`, `range`, binding time, `source`, and the `expression` of a derived parameter beside its computed value.
- `parameters` on each `FeatureModel`: every parameter of every feature under it (from `featureTree:` or its directory), bound or not, with the feature's dotted `path` (`Heater.Fan`), `default`, `unit`, `range` and `expression`; `value` is the `--config` value, else the fixed, derived or default value (GH #535). A document that tables every parameter of the product line loops over it.
- A top-level `meta`: `commit`, `dirty`, `syscribeVersion`, `generatedAt`, `config`.

With `--config <C>` the bodies hold that Configuration's parameter values and the top level carries its `effectiveParameters`. The plain export is unchanged. `syscribe spec export` documents every member; `schemaVersion` changes when a member changes meaning.

### Static HTML site (`export-html`)

`export-html` generates a self-contained, **offline** HTML website for the whole model — a navigable per-element site for publishing, sharing, or reviewing without the toolchain or a running server.

```bash
syscribe -m model/ export-html --out site/            # write the site to site/
syscribe -m model/ export-html --out site/ --css my.css   # supply your own stylesheet
```

It writes `index.html`, per-element pages under `elements/` (frontmatter, rendered doc, resolved cross-reference links, embedded SVG/Mermaid diagrams), report pages (`validation`, `coverage`, `traceability`, and `heat` - the FMEA / HARA / TARA heat tables), a client-side search index, and `all-elements.html`, the complete element listing. Each page's sidebar is focused — the top-level packages, the siblings along the path to the element, and its children — so the site stays linear in size on a large model; the full tree is one click away under "All elements". `--css <file>` replaces the bundled default `style.css`; the output bundles all assets (no CDN) so it renders with no network. (For an interactive, live-reloading browser, see `syscribe-server`.)

---

## Safety ↔ security co-analysis

`co-analysis` is the cross-domain view that links the functional-safety layer (`HazardousEvent`, `SafetyGoal`) to the cybersecurity layer (`DamageScenario`, `ThreatScenario`). It answers: *which cyber threats can violate each safety goal/hazard, and which safety-relevant damage scenarios are not yet linked?*

```bash
$ syscribe -m model/ co-analysis            # readable grouped report
$ syscribe -m model/ co-analysis --json     # structured document
```

It builds the chain `ThreatScenario --damageScenarios--> DamageScenario --hazardRef--> HazardousEvent/SafetyGoal` (plus a `ThreatScenario`'s own direct `hazardRef`). For each safety goal/hazard that is a `hazardRef` target it lists the safety-relevant damage scenarios and the threats that lead to them; a final section lists safety-tagged damage scenarios with no `hazardRef` (the **W030** gaps). `--json` emits `{ goals: [{ id, type, damageScenarios, threats }], unlinkedSafetyDamage: [...] }`. With no relevant content it prints a notice and exits 0.

Add `hazardRef:` (string or list) to a `DamageScenario`/`ThreatScenario` to declare the link. An unresolved or wrong-type `hazardRef` is error **E844**; a safety-tagged damage scenario lacking one warns **W030** (gate with `validate --deny W030`). See the [safety-analysis guide](../model-guide/safety-analysis.md).

---

## Cybersecurity risk determination

`cyber-risk` lists every `ThreatScenario` with its ISO/SAE 21434 §15.8 risk (severity × feasibility), treatment decision and treatment status. It answers the central 21434 question: *which threats are above the risk-acceptance line and how were they treated?*

```bash
$ syscribe -m model/ cyber-risk            # Markdown table
$ syscribe -m model/ cyber-risk --json     # JSON array
$ syscribe -m model/ cyber-risk --format html   # impact x feasibility heat table (md|html|json)
$ syscribe -m model/ cyber-risk --format mermaid # the threat graph: threat > damage > asset > goal > control (dot|mermaid|plantuml|svg)
```

`--format md|html|json` switches to the **TARA heat table**: impact (rows) x attack feasibility (columns) coloured by the risk level of the configured `[cyber]` method, with each threat placed in its cell (threats with an unknown impact or feasibility are listed as not placed). `html` is a standalone self-contained page (inline CSS, no scripts, no network). The default and `--json` outputs are unchanged.

Severity = the max `damageSeverity` over the threat's `damageScenarios` (`negligible`=0 … `severe`=3); feasibility from `attackFeasibility` (`very_low`=0 … `high`=3); `score = severity + feasibility` → **low** (0–1), **medium** (2–3), **high** (4), **critical** (5–6), or **unknown** if either input is missing. Each row shows `severity`, `feasibility`, computed `risk`, `riskTreatment` (or `—`), whether a `CybersecurityGoal` addresses it, and a `flag` (`untreated` when it trips W031, `unknown`, or `ok`). `--json` emits an array of `{id, severity, feasibility, risk, treatment, addressed, flag}`. With no `ThreatScenario`s it prints a notice and exits 0.

**Configurable method (GH #222).** The rank-sum above is the default. With a `[cyber]` table in `.syscribe.toml` (`method = "annex"`, `[cyber.risk_matrix]`, `[cyber.cal_table]`, `[cyber.cal_by_risk]`, `[cyber.attack_potential]`) the report uses the configured matrix and adds `Vector`, `Risk value` and `Expected CAL` columns (JSON adds `method`, `attackVector`, `riskValue`, `expectedCal`) under a header naming the method. The `annex` tables are *example* tables, not normative — verify against your copy of ISO/SAE 21434. See the [ISO/SAE 21434 guide](../guides/iso-21434.md). Malformed entries raise `W640` and fall back to defaults.

Set `riskTreatment:` (`avoid`/`reduce`/`share`/`retain`; invalid → **E845**) and an optional free-text `residualRisk:` on the threat. A high/critical-risk threat with no treatment and no addressing `CybersecurityGoal` warns **W031** (gate with `validate --deny W031`); a `CybersecurityGoal` whose `calLevel` is below the expected CAL for its threats' max risk warns **W032**. See the [safety-analysis guide](../model-guide/safety-analysis.md).

---

## Quantitative HW safety metrics

`metrics` judges every `SafetyGoal` on one quantitative figure computed from the `FaultTree`(s) whose `topEvent` resolves to that goal. Three modes:

- **continuous, with coverage data** (a contributing event declares `diagnosticCoverage`): the ISO 26262-5 §8–9 first-order roll-up — SPFM, LFM (when `latentDiagnosticCoverage` is given) and PMHF/PFH (`λ_RF + λ_DPF`);
- **continuous, rate-only** (no coverage data): a PFH figure — the exact (BDD) top-event probability over the tree's `missionTime`, divided by it;
- **demand** (`target: {mode: demand, proofTestInterval: ...}` on the goal): PFDavg, summed over the minimal cut sets.

```bash
$ syscribe -m model_auto/ metrics                 # Markdown table: SafetyGoal | ASIL | SIL | Mode | SPFM | LFM | Figure | Target | Basis | Verdict
$ syscribe -m model_gti/ metrics --sensitivity    # per goal: each event's figure/verdict with λ ÷10 and ×10
$ syscribe -m model_auto/ metrics --config CONF-X # only goals active in that Configuration
$ syscribe -m model_auto/ metrics --json          # JSON array, see below
```

```
$ syscribe -m model_auto/ metrics

| SafetyGoal | ASIL | SIL | Mode | SPFM | LFM | Figure | Target | Basis | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| SG-ENG-001 | D | — | continuous | n/a | n/a | PFH 2.741e-8 /h | 1e-8 (built-in default) | rate only (top event / mission time) | fail (unverified rates) |
| SG-ENG-003 | A | — | continuous | n/a | n/a | n/a | — | — | n/a |
```

The verdict is `pass`, `fail`, `no target` (no recognised limit for the goal), `n/a` (no fault tree, failure rates or `missionTime`, so nothing computed) or `not credible` (a contributing event, or the top event, fails with probability above `[reliability] plausibleProbability`, default 0.1, over the mission time — the figure is then no longer a rate). A verdict resting on rates whose `rateStatus` is neither verified nor secondary reads "(unverified rates)". The limit is the goal's own `target.value`, else `[reliability.targets.asil.<A-D>]` / `[reliability.targets.sil.<1-4>]` in `.syscribe.toml`, else the built-in ISO 26262 / IEC 61508 table; the report names which. The report also gives the exact top-event probability, the largest contributor (Fussell-Vesely importance) and, when different, the highest-Birnbaum event.

**Exit status.** `2` when a goal fails on a *gating* figure: the first-order roll-up always gates, but a rate-only PFH or a PFDavg figure gates only when the goal declares `target:` or `.syscribe.toml` sets the limit — otherwise its `fail` is advisory (exit `0`, noted on stderr; the same rule decides `W033` in `validate`). Usage errors exit `1`.

`--json` emits an array of `{id, asil, sil, spfm, lfm, pmhf, lambdaDpf, pass, verdict, mode, figure{metric,value,basis}, target{value,source}, rateOnly, topEventProbability, missionHours, unverifiedRates, notCredible, gates, targetIgnored, largestContributor, highestBirnbaum}` (plus `sensitivity` under `--sensitivity`).

> **First-order FMEDA approximation** from user-supplied λ and diagnostic coverage — verify independently before use in a safety case.

The roll-up is driven by the **minimal cut sets** of the goal's fault tree (`fault-tree analyze`): only reachable, non-`house` events with a non-negative `failureRate` in a cut set contribute, so `AND(a,b)` and `OR(a,b)` differ. `SPFM = 1 − λ_RF/Σλ` with `λ_RF = Σ λ_i·(1−DC_i)` over single-point (order-1) events; `LFM = 1 − λ_MPFL/(Σλ−λ_RF)` (only when an event sets `latentDiagnosticCoverage`); `PMHF = λ_RF + λ_DPF` (/h), where `λ_DPF` is the dual-point rate of the order-2 cut sets over the tree's `missionTime`. A contributing event with no `diagnosticCoverage` (or, once any event sets it, no `latentDiagnosticCoverage`) counts as 0 and raises **W985**; dual-point cut sets without a `missionTime` raise **W986**. Targets by ASIL — SPFM ≥ {B 0.90, C 0.97, D 0.99}, LFM ≥ {B 0.60, C 0.80, D 0.90}, PMHF < {B/C 1e-7, D 1e-8}/h; SIL 1–4 gate PMHF/PFH only (< {SIL1 1e-5, SIL2 1e-6, SIL3 1e-7, SIL4 1e-8}/h). A goal with a fault tree but no coverage data is judged on the rate-only figure (see above); a goal with no usable tree shows `n/a`. A goal that misses its target raises **W033** (gate with `validate --deny W033`). A `diagnosticCoverage`/`latentDiagnosticCoverage` outside `0.0`–`1.0` is **E846**. See the [safety-analysis guide](../model-guide/safety-analysis.md).

---

## Connectivity

`connectivity` exports the **connected slice of the model reachable from a chosen element** — the elements plus the connections between them — as a focused subgraph. It walks outward from the root over the part-to-part wiring and structure edges, then renders the reachable nodes and edges as a text tree, a JSON document, or styled Graphviz DOT. Running it on the **model-root element dumps the whole model**.

```
syscribe -m <root> connectivity <element> [--depth N] [--format text|dot|json] [--kinds <csv>] [--undirected]
```

- **`<element>`** — the root of the walk (qualified name or stable id). An unknown element prints to stderr and exits non-zero.
- **`--format text|dot|json`** (default `text`):
  - **text** — an indented tree (`├──`/`└──`/`│  ` connectors) rooted at the element. Each node line is `<qualifiedName> [<Type>]`; each child line carries the traversed edge kind, e.g. `└── [connection] PortDemo::Motor [PartDef]`. A node already expanded elsewhere is shown but not re-expanded — marked ` (*)` — so cyclic models terminate.
  - **json** — `{ "root": "<qname>", "nodes": [{"qualifiedName","type","id"}], "edges": [{"from","to","kind"}] }`.
  - **dot** — Graphviz DOT styled so element families read by shape, definitions get a double border, and the wiring stands out (see the styling legend below). Pipe to Graphviz: `syscribe -m model/ connectivity UAV::Airframe --format dot | dot -Tsvg -o airframe.svg`.
- **`--depth N`** — bound the walk to N hops (default: unbounded). `--depth 0` yields only the root; `--depth 1` adds its direct neighbours.
- **`--kinds <csv>`** — override which edge kinds to follow (case-insensitive, comma-separated). Recognised: `connection,flow,binding,succession,featureTyped,featureSubsets,contains,typedBy,supertype,subsets,redefines,satisfies,verifies,derivedFrom,allocatedFrom,allocatedTo,conditionalOn`. The default set is `connection,flow,binding,succession,featureTyped,contains,typedBy` — the wiring plus structure, so the model-root element reaches the whole containment tree and each part reaches its sub-part types.
- **`--undirected`** — follow edges in both directions (default: outbound only, following the wiring direction).

The wiring edges (`connection`/`flow`/`binding`/`succession`) come from the `connections:`/`flowConnections:`/`bindingConnections:`/`successionConnections:` frontmatter on `Part`/`PartDef`/`Action`/`ActionDef`; each endpoint feature chain is resolved to its owning element (a feature's `typedBy:` type, else the chain as a qualified name/id). The `featureTyped` edge links a part to the type of each inline `features:` entry, so a structural walk reaches a part's sub-part types; the `featureSubsets` edge links it to the feature an inline entry `subsets:` (GH #600; not part of the `E018` subsets cycle check).

```
$ syscribe -m model/ connectivity UAV::Airframe
UAV::Airframe [PartDef]
├── [featureTyped] UAV::Power::PowerSystem [PartDef]
│   └── ...
└── [featureTyped] UAV::Propulsion::PropulsionSystem [PartDef]
    └── [connection] ... (*)
```

> Deferred (MVP): rich edge labels — the `via` ConnectionDef/InterfaceDef and `fromEnd`/`toEnd` feature chains — are out of scope; edges carry their `kind` only.

### DOT styling legend

The DOT output is driven by a single source-of-truth style function so all renderers stay consistent. Three orthogonal encodings keep it scannable (and colorblind-safe — shape always disambiguates, colour never stands alone):

1. **Shape** encodes the element *family*: `box` (structure), `circle` (ports), `hexagon` (connections/interfaces), `cds` (flow), rounded `box` (behaviour), `note` (requirements/verification/ADR), `diamond`/`box3d` (variability), `folder` (packaging), `doubleoctagon`/`octagon` (safety/security), `tab` (views), `parallelogram` (allocation).
2. **Definition vs usage** — a definition (`*Def`) gets `peripheries=2` (double border); the matching usage shares the shape with a single border.
3. **Colour** encodes the domain/concern as a **pale fill + saturated border** (blue structure, cyan connections, green behaviour, purple variability, gray packaging, red/amber safety, violet security).

Edges are styled per kind: containment is dashed grey, typing/supertype is solid black, the **wiring stands out at `penwidth=2`**, and traceability (`verifies`/`satisfies`/`derivedFrom`) is coloured-dashed. A `Legend` subgraph at the bottom of the DOT documents the family→shape mapping.

---

## N² interface matrix (`n2`)

```bash
syscribe -m model/ n2 [<qname>] [--depth <N>] [--format text|html|json] [--interfaces-only] [--allocations]
```

Generates an N² (N-squared) interface matrix (§16): the in-scope `PartDef`/`Part` elements sit on the diagonal, and the off-diagonal cell **(row R, col C)** lists the interfaces directed from R to C — each a named interface from the connecting `connections:`/`flowConnections:` entry's `typedBy:` (ConnectionDef/InterfaceDef) or its `name`. Derived read-only from the wiring you already authored.

- No `<qname>` → every part in the model is on the axis; a `<qname>` → the composite's subpart types, expanded `--depth` levels (default 1).
- `--format` `text` (ASCII grid) / `html` (self-contained `<table>`) / `json` (`{ scope, elements, matrix: { R: { C: [{kind, name}] } } }`).
- `--allocations` adds `allocatedTo:` edges; `--interfaces-only` drops elements with no interfaces.

```text
N² Interface Matrix — UAV::Airframe (depth 1)

                    AvionicsBay  PayloadBay  PowerSystem  PropulsionSystem
AvionicsBay         ■            —           —            —
PayloadBay          —            ■           —            —
PowerSystem         PowerConn…   PowerConn…  ■            PowerConn…
PropulsionSystem    —            —           —            ■
```

## IEC 62443 zones & conduits (`zones`, `conduits`)

```bash
syscribe -m model/ zones [--coverage] [--json] [--format dot|mermaid|plantuml|svg]
syscribe -m model/ conduits [--json]
```

Lists `Zone` elements (§13) with their `targetSL`/`achievedSL`, member count, and SL gap status, and `Conduit` elements with from/to zones, `achievedSL`, and whether the conduit boundary meets the higher connected zone's required SL. `zones --coverage` prints a Zone × SecurityControl cross-table: a control counts for a zone when it is allocated (an `Allocation` element or `allocatedTo:`) to one of its parts (`members:` or `inZone:`), to the zone or to a conduit touching it, or a touching conduit names it in `implementedBy:`. `zones --format dot|mermaid|plantuml|svg` draws the whole model's zones (compound nodes holding their parts and controls, red with an `SL gap` badge when short) and conduits (edges labelled `CD-… · SL achieved/required`, weak ones red, heavy and dashed) as the `ZoneConduit` diagram; the level logic is `syscribe_model::zones`, shared with the report.

## Multi-repository composition (`repos`)

```bash
syscribe -m model/ repos [list] [--json]      # configured repos: path, ref, on-disk + sync status
syscribe -m model/ repos status [--json]      # whether each pinned repo is at its ref; exit 2 on drift
syscribe -m model/ repos sync [--all | <alias>]   # git fetch + checkout <ref> for pinned repos
```

Inspects and synchronises the peer repositories declared in the model-root `.syscribe.toml` `[repos]` table (§14). Each entry has a `path` (required, relative to `.syscribe.toml`), `root` (default `model/`) and optional `ref`. A package `_index.md` mounts a peer sub-tree with `repoImports: [{repo, qname, as}]`. Cross-repo `verifies:`/`derivedFrom:`/`satisfies:`/`allocatedTo:` references resolve against the local model first, then each loaded repo in declaration order — by global stable ID or qualified name. Validation rules `E510`–`E515`/`W510`–`W512` ([rules](../validation/rules.md#multi-repository-composition-e510e515-w510w512-w514-14), [guide](../model-guide/multi-repo.md)) are active only when `[repos]` is configured.

**Reproducibility gate.** When a repo has a `ref:`, validation compares the peer work tree's `HEAD` against it and emits `W511` on drift — gate CI on a pinned composition with `validate --deny W511`. `repos status` reports the same drift and exits `2`; `repos sync` brings the checkout back to the `ref:`. When `path` is a **git submodule**, `W512` additionally flags a `ref:` that disagrees with the parent's `.gitmodules` gitlink pin (`--deny W512`) — so `[repos]` and submodules stay consistent.

## Foreign-source ingestion (`plugins`, `annotations`)

```bash
syscribe -m <root> plugins run <alias> --dry-run
syscribe -m <root> annotations scan <qname-or-label> --dry-run
```

Two ways to let a package's subtree come from something other than Syscribe Markdown; either way the package is read-only to Syscribe and its elements merge into the graph like native ones. A package `_index.md` with **`foreignFormat: <alias>`** is handed to an external **stdio plugin** — any-language subprocess declared as `[plugins.<alias>]` in `.syscribe.toml`, which receives one JSON request on stdin and answers with an `{elements, diagnostics}` envelope (no sandbox; `timeout_ms` is the only enforced limit). A package with **`annotationFormat: <label>`** plus `marker:`/`include:`/`exclude:` is scanned in-process for **comment markers** in ordinary source files, each carrying literal frontmatter YAML. `plugins run` invokes one plugin live and prints its raw envelope; `annotations scan` scans one package in isolation — neither merges nor validates, so they are the authoring loop for a plugin or a marker. Codes: `E550`/`E551`/`W550`–`W553` (plugins), `E560`/`E561`/`W560`–`W563` (annotations), `E108` (duplicate qualified name, any origin). See [stdio plugins](../model-guide/stdio-plugins.md) and [annotated source](../model-guide/annotated-source.md).

```bash
syscribe -m examples/stdio-plugins/toy-python/model/ plugins run toydsl --dry-run
```

## Generators (`generate`)

```bash
syscribe -m <root> generate <alias> [--config <C> [--stage <S>]] [--out <dir>] [--dry-run]
syscribe -m <root> generate <alias> --check [--config <C>] [--stage <S>] [--out <dir>]
syscribe -m <root> generate <alias> --print-request [--config <C> [--stage <S>]]
```

Runs a **generator plugin** — a `[plugins.<alias>]` entry with `kind = "generator"` (GH #373, `ADR-SYS-GEN-001`, `REQ-TRS-PLUGIN-002`/`003`) — that turns model elements into files: interface stubs, glue, ARXML. The plugin gets `{protocolVersion, alias, modelRoot, outDir, config?, exportSchemaVersion, elements, effectiveParameters?}` on stdin (`elements` is the element list of `export --resolved`, projected with `--config`) and answers `{files: [{path, content, sources}], diagnostics}`. Syscribe writes the files itself, under `--out` (default: the entry's `out`, else `<root>/generated/<alias>`), through the guarded write layer (`--dry-run`, `[agents] protected_paths`, `--by`/`--commit`); a path that leaves the directory, a duplicate, a source that names no element that was sent, a crash, a timeout or an invalid response is **`E554`** and nothing is written. It records `<out>/.syscribe-generated.json`: per file the content hash and, per source element, its suspect projection hash. **`--check`** writes nothing and exits `2` on a file edited by hand, a source that changed or vanished, fresh output that differs from the file on disk, or a file missing or left over; `1` on an error. `validate = true` on the entry makes `validate` report the manifest-only cases as **`W554`**. A plugin of another `kind` is `E552`. With `--config` the request also carries **`variability`** — every feature, parameter and constraint of the Configuration with its resolved `state` (`selected`/`deselected`/`undecided`), `open` flag, value, source and stage (GH #592, `ADR-SYS-GEN-002`) — taken at `--stage` when given, and `guards[]`, the rules the open items can break as expression trees a generator turns into runtime checks (GH #620, `ADR-SYS-GEN-003`; `params check --json` names the same guard ids); `[plugins.<alias>.options]` arrives unread as `options`. **`--print-request`** prints the request and runs nothing. The request and response schemas are `syscribe schema generator-request` / `generator-response`. See [generators](../model-guide/generators.md), `examples/generators/aidl-stub/` and `examples/generators/aconfig/` (Android aconfig flags from a staged Configuration).

```bash
syscribe -m examples/generators/aidl-stub/model generate aidl-stub --check
syscribe -m examples/generators/aconfig/model generate aconfig --check
```

## ReqIF import (`import-reqif`)

```
syscribe -m <root> import-reqif <file.reqif> [--into <package>] [--id-prefix <PFX>] [--class <reqClass>] [--domain <reqDomain>] [--update] [--prune] [--dry-run]
syscribe -m <root> import-reqif --adopt <package> [--label <label>] [--dry-run]
```

Creates one draft `Requirement` per SPEC-OBJECT (folders and test cases skipped), keeping the OEM identifier in `extRef: ["reqif:<id>"]`. Re-importing is idempotent; `--update` rewrites the name and body of already-imported requirements. A custom `--id-prefix` must be registered under `[ids.prefixes]`. CSV/Excel mapping is not implemented yet (GH #241).

Into an `importedFrom:` package — or a new package, which the import creates with `importedFrom: reqif` — it writes read-only base files (`type`, `id`, `name`, `extRef`, `origin`, the source text) and seeds an overlay per new requirement (`status: draft`, `--class`, `--domain`, `baseHash`); `--update` rewrites the whole base file and never touches an overlay; the `extRef` join is limited to the package; new ids (and `next-id`) skip every id an overlay names; a requirement no longer in the document is reported as `missing in source`, and `--prune` deletes its base file, leaving its overlay dangling (`E570`). `--adopt <package> [--label <label>]` converts an earlier import: it sets `importedFrom:`, moves every local field into overlays and copies a locally extended body into the overlay's local notes (`--dry-run` shows the plan; refused if already imported or an overlay exists). See `syscribe help import-reqif` and `syscribe spec import` (which also gives the five-rule importer contract for other tools).

## ReqIF export (`export-reqif`)

```bash
syscribe -m model/ export-reqif [--output <file>] [--scope <qname>] [--config <CONF>] [--include-tests] [--zip]
```

Exports native `Requirement` elements (and their packages) as a **ReqIF 1.2** XML document (§21) for import into DOORS Next / Jama / Polarion / PTC. Each requirement → a `SPEC-OBJECT` (id/name/status/sil/asil/domain attributes + an XHTML `DESC` from the body); packages → a nested `SPEC-HIERARCHY`; `derivedFrom:` → `DERIVED_FROM` relations; `--include-tests` adds `TEST_CASE` objects + `VERIFIED_BY`. `--output` writes `<file>.reqif` (`.reqifz` with `--zip`). Export-only.

## Views (`view render`)

```bash
syscribe -m model/ view render <View|ViewDef> [--format tree|table|json|mermaid|latex|markdown|csv|html] [--config <CONF>] [--out <file>]
```

**Table views for documents.** A view with `columns:` declares the table a document prints of it — which fields, under which headings, in which order — so a document generator needs no code per table:

```yaml
type: View
name: OpenQuestions
expose: [{target: "Planning::**", filter: "type == PlanningItem and tag == external-input"}]
rows: questions            # one row per question, not per element
where: "status == open"
columns:
  - {field: ref, heading: Question}
  - {field: text, heading: Text, width: 6cm}
  - {field: recommended, heading: Recommendation, empty: "—"}
sort: [ref]
caption: "Open questions"
```

`rows:` takes one row per entry of a list inside each element (`questions`, `parameters`, `parameterConstraints`, `features`, …); `where:` keeps the rows that match (`<field> == <value>`, `!=`, `and`/`or`/`not`); `sort:` orders them (`-field` descending); `nest: parent` indents children under their parent; `marks:` flags rows with a symbol and a note under the table. `--format latex` writes a `longtable` with a caption and a label (`tab:open-questions`), `markdown` a pipe table, `csv` RFC 4180 and `html` a `<table>`, each escaped for its target; `--config` gives parameter rows that Configuration's values. `validate` reports a malformed declaration (**E507**) and a column that names an unknown field (**W504**). The fields a row answers to are listed in `syscribe help view`. `rows: parameters` over a single-file FeatureModel lists the parameters of every `featureTree:` entry, with the feature's dotted path as `feature` (GH #535). In LaTeX a `width:` column is ragged-right (`>{\raggedright\arraybackslash}p{…}`, so load `array`) and a long mark note wraps (GH #536).

**Expose targets.** A relative `expose:` target is looked up from the view's package outwards, but a sibling view with the same name gives way to the element of that name at the model root, so a view `Views::Requirements` exposing `Requirements::*` lists the package `Requirements`. A leading `::` (`::Requirements::*`) or the root package's name (`Demo::Requirements::*`) names a target from the root. A wildcard over a view selects nothing and is **W502** (GH #534).

Materialises a `View`: the elements its `expose:` entries select — a name, `Pkg::*` (direct members) or `Pkg::**` (subtree), a `{target, isRecursive, filter}` map — narrowed by `filterCondition:` / `filter:` (`@MetadataName`, `not`, `and`, `or`; other clauses are reported and treated as true) and inherited through the `typedBy:` ViewDef. The default format follows the view's `rendering:` (`asTreeDiagram` → tree, `asTableView`/`asElementTable` → table, `asInterconnectionDiagram` → mermaid). Read-only.

## SysML v2 export (`export-sysml`)

```bash
syscribe -m model/ export-sysml [<package-qname>] [--out <file|dir>]
```

One-way export of the model (or one package's subtree) as **SysML v2 textual notation** (`ADR-SYS-SYSMLV2-002`, `REQ-TRS-SYSMLV2-037`..`-042`). The directory/qname tree becomes nested `package`s; `PartDef`/`Part`, `PortDef`/`Port`, `AttributeDef`/`Attribute`, `ConnectionDef`/`Connection`, `InterfaceDef`/`Interface`, `ItemDef`/`Item`, `RequirementDef` and native `Requirement` (as `requirement def`, body as `doc /* */`) are rendered with `supertype:` as `:>`, `typedBy:` as `:`, `multiplicity:` as `[n]`, usage `subsets:`/`redefines:` as `:>`/`:>>`, `satisfies:` as `satisfy <target>;` (a package-level `satisfy R by X;` for non-part elements) and a requirement's `verifies:` as `verify <target>;`; inline attribute `value:` + `unit:` as `= 5 [kg]`; `ConstraintDef`/`CalculationDef` (and usages) with their parameters and expression text (`REQ-TRS-SYSMLV2-049`..`-052`); `ActionDef`/`Action` and `StateDef`/`State` bodies as the statements ingestion reads back (anything it would not read back identically becomes a `// ... not exported (<reason>)` comment; `REQ-TRS-SYSMLV2-056`..`-058`). Names that are not basic identifiers (stable ids such as `REQ-X-001`, reserved words) are `'quoted'`. Every other element type becomes a `// skipped: <qname> (<type>)` comment and is counted in the trailing summary and on stderr. Output goes to stdout, to one file (`--out <file>`) or, with an existing directory / trailing `/`, one `<TopLevel>.sysml` per top-level element. Deterministic, never modifies the model; ingestion of `.sysml` stays read-only. MCP equivalent: the read-only `export_sysml` tool (returns the same text).

## SBOM generation (`sbom`)

```bash
syscribe -m model/ sbom [--format cyclonedx|spdx] [--config <CONF>] [--output <file>] [--include-tests] [--scope <qname>]
```

Generates a Software Bill of Materials (§18) from the `implementedBy:` links on `Part`/`PartDef` (and, with `--include-tests`, `TestCase.sourceFile:`). A value matching `<registry>:<package>@<version>` (registries `crates.io`/`npm`/`pypi`/`maven`/`nuget`/`github`) becomes a package component with a PURL (`pkg:cargo/tokio@1.38.0`); any other value is a local file component. Local components link back to the requirements the part satisfies (CycloneDX `externalReferences` / SPDX `GENERATED_FROM`). `--format cyclonedx` (default, CycloneDX 1.6) or `spdx` (SPDX 2.3); `--config` projects to a variant; `--output` writes a file.

## Behavioral coverage (`behavioral-coverage`)

```bash
syscribe -m model/ behavioral-coverage [<qname>] [--depth N] [--format text|json] [--uncovered-only] [--include-planned]
```

Reports how completely the **active** `TestCase` elements exercise the behavioral elements (`ActionDef`/`Action`/`StateDef`/`State`) (§20). A behavioral element is covered when an active test reaches it by any of four paths: source overlap (`TC.sourceFile` under `B.implementedBy`), requirement chain (`verifies` → `satisfies` → element `typedBy`/`supertype` B), test function (a `testFunctions[].file` under `implementedBy`), or allocation (the satisfying element `allocatedTo` B). `--include-planned` adds draft/review/approved tests in a separate column; `--uncovered-only` filters; `text`/`json` output with a coverage percentage.

## Change impact analysis (`impact`)

```bash
syscribe -m model/ impact <qname|id> [--direction downstream|upstream|both] [--depth N] [--format text|json|dot] [--kinds <csv>]
```

Traverses the traceability graph (§17) from an element and reports every reachable node, its hop distance, and the connecting edge kind — "if I change this, what else may need to change?". **Downstream** follows reverse links (`derivedChildren`, `verifiedBy`, `satisfiedBy`, `specializedBy`, `subsettedBy`, `typedUsages`, `refinedBy`, `conditionalOn`, `allocatedFrom`, `safetyGoalChildren`); **upstream** follows forward links (`derivedFrom`, `verifies`, `satisfies`, `supertype`, `subsets`, `typedBy`, `refines`, `allocatedTo`, `derivedFromSafetyGoal`). `subsets` covers an element's own `subsets:` and those of its inline `features:` entries (GH #600); `typedBy` likewise covers an element's own `typedBy:` and those of its inline `features:` entries (GH #605), so a change to a definition reaches every usage it types. `--depth` limits hops, `--kinds <csv>` restricts edge kinds to `supertype`, `subsets`, `typedBy`, `derivedFrom`, `verifies`, `satisfies`, `refines`, `models`, `allocatedTo`, `derivedFromSafetyGoal`, `appliesWhen` (or a declared link-type name or its `inverse`); an unknown name is a usage error (message lists the valid names, exit `1`); `text` / `json` / `dot` output. Cycle-safe.

User-defined links (`links:`, declared under `[linkTypes]`) are traversed too — upstream along the link, downstream against it — and `--kinds` accepts custom link-type names (e.g. `--kinds mitigates,partiallySatisfies`). A link type that `extends` a built-in link is also traversed as that base kind. To walk a single link type, use [`follow`](#follow-one-link-type-follow).

## Which elements, requirements and tests a file serves (`owners`)

```bash
syscribe -m model/ owners <path | directory | path#symbol>... [--json]
```

Before changing code, `owners` (GH #485, `ADR-SYS-HARNESS-001`) lists what it serves: the design elements whose `implementedBy:` names the path itself (`exact`), a path inside the queried directory (`inside`) or a directory above it (`above`); the requirements those elements `satisfies:`, with their status (and a requirement whose own `implementedBy:` names the path); and the TestCases that verify those requirements or elements, plus the TestCases whose `sourceFile:` names the path, with what they verify. For `path#symbol`, entries without a symbol and entries with the same symbol match, a different symbol of the same file does not. Entries are resolved exactly as `W023` and `trace-code` resolve them; the queried path may be relative to the working directory or the repository root, absolute, or `repo:`/`model:`-prefixed (outside the repository: exit `1`). Read-only; exit `0` also when nothing names the path. `--json` gives `{schemaVersion, results: [{query, path, symbol?, designElements, requirements, tests}]}`. MCP: `owners {path}`. It is the reverse of `trace-code` below; `impact --files` walks everything a change reaches.

## Requirement quality lint (`req-lint`)

```bash
syscribe -m model/ req-lint [<id|qname|package>...] [--status <s,...>] [--enable <codes>] [--only <codes>] [--show-waived] [--ears] [--json] [--deny <codes>]
```

Checks the obligation sentences (`shall`, `must`, `should`) of native Requirements for the wording ISO/IEC/IEEE 29148 asks a reviewer to question (GH #586, `ADR-SYS-REQLINT-001`): **W110** vague term, **W111** escape clause, **W112** placeholder, **W113** `must`/`should`, **W115** a bound with no unit, **W117** a word a Term lists under `avoid:`, **W118** a sentence whose EARS class differs from `earsPattern:`, and the opt-in **W114** (two `shall` in a sentence) and **W116** (undefined acronym). Deterministic; every status, drafts included. A word inside a glossary `Term` is not reported as vague. Each finding is `file:line:col: CODE ID message` followed by the sentence; `--json` prints `{id, file, line, col, item, code, matched, sentence, message, waived, ears, status}` rows (with `--ears` an object `{findings, sentences, earsCounts}`). Exit `0`, `1` on a usage error or a malformed `[reqLint]` table, `2` when a `--deny` code is found. Waive a judged finding with `set <REQ> lintWaiver.add code=W110 match=<word> reason="…" --by <you>`. See [Requirement lint and glossary](../model-guide/requirement-lint.md).

## Project glossary (`glossary`)

```bash
syscribe -m model/ glossary [list | show <term> | uses <term> | candidates] [--json]
```

Lists the `Term`s of the model and of `repoImports:`-mounted peers (`list`), one term by name, synonym, acronym, id or avoided word (`show`), the requirements whose normative text uses it (`uses`), and the undefined acronyms and vague words the lint flags with counts — what to define first (`candidates`). Read-only; MCP `glossary` and `req_lint` return the same data.

## Code no element names (`trace-code`)

```bash
syscribe -m model/ trace-code [--root <repo>] [--json] [--all] [--write-baseline]
```

Lists the code units under the `[traceCode]` roots of `.syscribe.toml` (cargo crates, build directories, single files — per the `units` rules) that no `implementedBy:` or `sourceFile:` names: neither the unit itself, a file inside it, nor a directory above it (GH #451). Paths resolve exactly as for W023. The baseline file (`[[untraced]]` entries with `path` and `reason`) records accepted gaps and only shrinks: exit `2` on a new untraced unit or a baseline entry that is now traced, gone or no longer a unit; `0` otherwise; `1` on a usage or configuration error (including no `[traceCode]` table). `--write-baseline` refreshes it (reasons kept, new entries `TODO`, stale ones dropped) through the guarded write layer; `--all` adds the traced units and what names them; `--json` follows `crates/syscribe/schemas/trace-code.schema.json`. `[repos]` peers with their own `[traceCode]` table are checked against their own elements. `[traceCode] validate = true` adds W326/W327 to `validate`; malformed entries are W328. A `roots` entry that resolves outside the repository root is a configuration error (W328; `trace-code` exits `1`) that points to `repo_root` (GH #589): for code in another git repository, set `repo_root` to a common parent or make it a submodule. MCP: `trace_code`. See `syscribe help trace-code` and [traceability](../model-guide/traceability.md).

## Lint external docs (`lint-docs`)

```bash
syscribe -m model/ lint-docs <path>... [--json] [--deny <CODES>]
```

Scans external `.md` and `.svg` files for references to model elements that no longer resolve: stable-ID tokens in prose (**W099**), qualified names inside ` ```mermaid ` blocks (**W100**), SVG `sysml:ref` manifests (**W101** — a ref to a port/sub-state/action step of a resolvable element is valid, the same ancestor rule `validate` applies as W402), and local image/diagram embed paths (**W102** — remote URIs accepted). Qualified names in *prose* are deliberately not resolved (false-positive prone). Exits `1` on any W099–W102 finding (CI-gateable as-is). Scanning a model directory also reports advisory **W103** for a package `_index.md` that hand-enumerates three or more of its own members — membership is generated by `show <package>`; W103 does not change the exit status unless you opt in with **`--deny W103`** (comma-separated, repeatable; only the codes W092, W094, W095 and W099–W103 are accepted, and denying W092 or W099–W102 is a no-op since they already fail). It also checks item and question citations (`REQ-X#slug`, `REQ-X#5`, `REQ-X item 5`, `PI-Y#Q3`) with the rules `validate` applies to element bodies: **W092** for an item or question that does not exist (fails the run) and advisory **W094** for an answered question still cited with "to confirm"-style wording (`[references] open_markers`); `--deny` accepts both. With `[references] copied_values = true` it reports advisory **W095** for a numeric literal equal to the current value of an attribute of an element the document references with a value reference `{{Elem.attr}}` (see [value references](../model-guide/value-references.md)); `--deny W095` makes it gating. Every `<path>` must exist: a nonexistent path is a usage error (named on stderr, nothing scanned, exit `1`), as are an unknown `--deny` code and an unknown option.

### Other document types and `render`

`lint-docs` also reads the text documents of other languages: `.tex`, `.typ`, `.adoc`, `.html` and `.txt` in a directory scan (or the list in `[documents] extensions`), and a file named on the command line. They get the checks that read prose — stable ids (**W099**), item and question references (**W092**, **W094**), copied values (**W095**) — and **W098** for a value reference that does not resolve.

`render <file>` writes such a document with each value reference replaced by the current value and unit, escaped for the target (`150\,ms` and `120\,\textdegree{}C` in LaTeX, `150~ms` in Typst, `150&#8239;ms` in HTML). Where `{{ }}` clashes with the language, choose the delimiters per file type:

```toml
[documents]
paths = ["../doc"]              # what `refs <Elem>.<attr>` scans
extensions = ["tex", "typ"]     # default: tex, typ, adoc, html, txt

[documents.delimiters]
tex = ["<<", ">>"]
```

```bash
syscribe -m model/ render doc/chapter.tex --out build/chapter.tex                      # <<Limits.maxTemp>> → 120\,\textdegree{}C
syscribe -m model/ render doc/chapter.tex --config CONF-HTR-001 --out build/chapter.tex # that variant's parameter values
syscribe -m model/ lint-docs doc/                                                      # stale ids and references in the .tex files
syscribe -m model/ refs Rig.settle                                                     # lists the uses in doc/
```

A reference that does not resolve stops `render` with `<file>:<line>: E331: …` and nothing is written. See [Value references](../model-guide/value-references.md#in-external-documents).

### Documents from templates (`doc`, `render --template`)

```bash
syscribe -m model/ doc list [--json]
syscribe -m model/ doc build <Document>... | --all [--check] [--config <CONF>]
syscribe -m model/ render --template <file> [--out <file>] [--config <CONF>] [--escape <target>]
```

A `Document` element (`type: Document`, `template:`, optional `rendered:`, `artefacts:`, `version:`, `audience:`, `config:`) declares a document that is mostly hand-written text with values, tables, element text and diagrams from the model at marked places. `doc build` renders its template and writes the rendered file plus `<rendered>.manifest.json`; `doc build --check` writes nothing and exits `2` naming what is out of date — a value that changed (shown with what it is now), an element, view or diagram that changed or no longer resolves, a changed template, a hand-edited rendered file, a missing or older artefact. syscribe writes text; LaTeX, Typst or pandoc make the PDF.

The template engine is minijinja (Jinja syntax), strict: an unknown element, attribute, view or variable stops the render with `<template>:<line>: …` and nothing is written. A LaTeX result uses `<< >>`, `<% %>` and `<# #>`; other results Jinja's own delimiters.

```latex
\title{<< document.name >> \\ \large Version << document.version >>}
The heater shall not exceed << value("Limits.maxTemp") >>.
<< view("Views::Parameters") >>
<% for r in elements(type="Requirement", where="status != draft") %>
\subsection{<< r.id >>: << r.name >>}
<< r | body >>
<% endfor %>
```

Helpers: `value()`, `element()`, `elements()`, `view()`, `diagram()`, `selected()`; variables `meta`, `parameters`, `document`; filters `body`, `quantity`, `latex`, `typst`, `html`, `md`. The full list is `syscribe help doc`; the guide is [Documents](../model-guide/documents.md). Keep filtering and ordering in views, not in templates.

## Review records (`reviews`)

```bash
syscribe -m model/ reviews [<qname>] [--open-only] [--json]
syscribe -m model/ reviews --coverage [--json]
syscribe -m model/ review <RR-id> [--json]
```

Lists `ReviewRecord` elements (§19) and their coverage. A `ReviewRecord` is a baselined, thin traceability anchor for a formal review; the discussion lives in the tool named by `recordedAt:`. `reviews <qname>` filters to reviews covering that element; `--open-only` to reviews with open action items; `reviews --coverage` prints the native-Requirement review-coverage cross-table; `review <RR-id>` shows one record in full.

## Trade studies (`trade-study`)

```bash
syscribe -m model/ trade-study [<TRD-id>] [--json]
```

When the model contains `TradeStudy` elements (§15), lists them or prints one study's full **normalised, weighted, ranked** scoring table (computed, never written). Without `TradeStudy` elements, the command falls back to the MagicGrid MoE-weighted trade study (`--profile magicgrid`, REQ-TRS-MG-007). `template TradeStudy` prints a skeleton. The MoE fallback can also rank on **recorded measurements** (GH #467): a MoE naming `mg_moe_measurement` (with `mg_moe_aggregate` `mean`/`max`/`p95`/`last`, `mg_moe_unit`, and `mg_moe_source: measurement` to score it) reads what `ingest-results --format records --config <CONF>` recorded for each Configuration. A recorded `fail` verdict or a measurement breaking its own limit is a `FAIL` knock-out, predicted and measured values are shown side by side, and `--json` carries `predicted`, `measured` and `violationReasons` per cell. `--results <dir | Configuration=file>` ranks records read from files outside the model instead (a CI artefact, or an earlier run), replacing the sidecar for the Configurations they cover. `--run <id>` ranks a retained run by id (GH #471): `ingest-results --run <id> --format records --config <CONF>` keeps the slim records, measurements included, in the run's own file `.syscribe/runs/<run>.json` (bounded by `[results] keep_run_records`), and `trade-study --run <id>` reads them in place of the sidecar, so an earlier run stays rankable after later ingests. A Configuration the run holds nothing for has no evidence, a run with no records for any compared Configuration is refused, `--run` and a `--results` directory are alternatives (a named `--results <Configuration>=<file>` overrides the run for one), and each cell's `evidence` carries the run id and says when the model changed since the run (`stale`). Each retained records-like run grows `results-history.json`. See `syscribe help trade-study`.

## MagicGrid grid (`magicgrid`)

```bash
syscribe -m <root> magicgrid [--audit] [--json]
syscribe -m <root> magicgrid --svg [-o <file>]
```

Buckets every element by its MagicGrid coordinate (`custom_fields: { mg_cell: <coord> }`) into the rows × pillars grid (B/W/S × 1–4) and prints it, flagging empty cells. `--audit` runs the gated MagicGrid validation and prints a one-screen findings/readiness summary with a PASS/FAIL verdict; `--svg` renders the grid as a standalone SVG (stdout, or `-o <file>`), usable as a `Diagram` companion. Read-only. See the [MagicGrid guide](../model-guide/magicgrid.md) and `syscribe help magicgrid`.

```bash
syscribe -m model_mg/ magicgrid
syscribe -m model_mg/ magicgrid --audit
```

## FMEA & fault trees (`fmea`, `fault-tree`)

```bash
syscribe -m model/ fmea report [--fmea-sheet <id>] [--json | --format md|html|json]
syscribe -m model/ hara matrix [--format md|html|json]
syscribe -m model/ hara trace [<SG|HE|REQ|package>] [--format dot|mermaid|plantuml|svg]
syscribe -m model/ fault-tree render <FaultTree-id> [--format mermaid|dot|svg|plantuml]
syscribe -m model/ fault-tree analyze <FaultTree-id> [--json] [--max-order N] [--no-ccf]
```

`fmea report` rolls up the `FMEAEntry` rows (grouped by `FMEASheet`) — each entry's failure mode, severity/occurrence/detection ratings, computed **RPN**, and recommended actions. `--fmea-sheet <id>` restricts the report to a single sheet (an unknown sheet exits 1); `--json` emits the structured document. `--format md|html|json` instead renders the **FMEA heat table**: severity (rows, 10 at the top) x occurrence (columns 1-10), each cell toned by the severity x occurrence product and each placed failure mode marked with its RPN band (>=200 critical, >=100 high, >=50 medium, else low); rows missing severity or occurrence are listed as not placed. `hara matrix [--format md|html|json]` renders the **HARA heat table**: S1-S3 x E1-E4 rows by C1-C3 columns, each cell the ISO 26262-3 Table 4 ASIL (QM, A-D), with every `HazardousEvent` and each `SafetyGoal` (in the cell of its highest-ASIL linked event) placed in it. `hara trace` draws the hazard-to-test graph (hazardous event, goal, requirements, test cases with the ingested verdicts, fault tree and arguments; gaps as red badges naming `W002`/`W003`/`W305`/`W300`) as the `Traceability` diagram. The model-crate module is `syscribe_model::heat`; `syscribe-server` serves the same three grids at `/heat`. `fault-tree render <FaultTree-id>` prints one `FaultTree` as a Mermaid `flowchart TD` (gates with their AND/OR type, basic events with their ids and referenced elements, edges from each gate's `inputs`); `--format mermaid|dot|svg|plantuml` (default `mermaid`) instead draws the analysed tree from the Diagram IR — IEC 61025 gate symbols, event shapes by `eventKind`, λ/probability labels, single points of failure and dual-point cut-set members highlighted, top-event probability on the root (`svg` is laid out by the embedded ELK); the same λ/DC data feeds the quantitative `metrics` rollup. `fault-tree analyze <FT>` evaluates the gate logic: **minimal cut sets** (with order and probability), the exact **top-event probability** over the tree's `missionTime` (event probability = `probability:` or `1 − e^(−λt)`), rare-event and min-cut-upper-bound approximations, per-event **Fussell-Vesely / Birnbaum / RAW** importance and a role (`single_point`, `dual_point`, `multi_point`, `irrelevant`, `unreachable`, `house`), and **beta-factor common-cause** expansion for events sharing a `ccfGroup:` + `ccfBeta:`. `--json` emits the structured document, `--max-order N` discards larger cut sets (probabilities stay exact), `--no-ccf` ignores CCF groups; a gate cycle exits 1. All are read-only. See the [safety-analysis guide](../model-guide/safety-analysis.md).

## Diagrams (`diagram export`, `render`, `plantuml`)

`diagram export` writes one `Diagram` element as PlantUML, Mermaid or static SVG from its Diagram IR; `render` prints a hand-authored diagram with element links injected; `plantuml` generates PlantUML companion files. The former CLI `diagram` toolkit (`list`/`render`/`measure`/`compose`/`layout`/`seq`/`req`) was removed under `ADR-SYS-VIS-001` (`REQ-TRS-VIS-013`) — `export` is the one `diagram` subcommand; layout happens in the browser, and companion SVG files are saved from there or rendered by `plantuml render`.

```bash
syscribe -m model/ diagram export <qname> [--format plantuml|mermaid|svg|dot] [--config <CONF> [--config <CONF2>]] [--out <file>]   # one Diagram → stdout or file; two --config draw a variant view
syscribe -m model/ diagram export --all [--format svg|mermaid|dot|plantuml] [--out-dir <dir>] [--check] [--config <CONF>]   # every Diagram → <model>/generated (at most one --config)
syscribe -m model/ render <diagram_path>                         # one Diagram element → stdout
syscribe -m model/ render <file> [--out <file>] [--escape latex|typst|html|markdown|none] [--open <s> --close <s>] [--config <CONF>]   # an external document with its value references replaced
syscribe -m model/ plantuml [<qname>] [--output <file>|-] [--dry-run]   # generate .puml
syscribe -m model/ plantuml render [--jar <path>] [--dry-run]    # render .puml → .svg
```

- **`diagram export <qname>`** (`REQ-TRS-VIS-009`/`-010`) writes the chosen output for one `Diagram` element, built from its IR (the `shapes:`/`edges:`/`layout:` manifest or the content derived from its `subject:`). `--format plantuml` (default) is the text `syscribe plantuml` writes; `--format mermaid` maps BDD/Requirement to a `classDiagram` and IBD/Allocation/UseCase/Custom to a `flowchart` with a `subgraph` per boundary and nested block (StateMachine → `stateDiagram-v2`, Sequence → `sequenceDiagram`), every node preceded by `%% ref: <QualifiedName>` so `W408`/`W409` apply to generated text; `--format dot` writes Graphviz DOT (a node per shape coloured by its tone, an edge per edge; written for the FaultTree/AttackTree/SafetyCase and Traceability/ZoneConduit/ThreatGraph analysis diagrams, total over every kind); `--config <C>` derives the diagram from the model projected onto that Configuration (an unknown configuration, or a diagram inactive in it, exits 1; `--all` takes a single `--config`); `--format svg` draws a standalone SVG per spec §8.16.5 (`sysml:ref` on every shape, `sysml:ref`/`sysml:source`/`sysml:target` on every edge) for **any** diagram with an IR (`REQ-TRS-VIS-016`): a fully pinned diagram is drawn from its `layout:` pins, every other one is laid out first by the embedded ELK — the same `elk.bundled.js` the browser uses, run in-process under QuickJS with the same options and the same Rust-computed node sizes, so the picture matches the browser's — with pins still honoured; only a diagram with nothing to draw exits 1 with `'<qname>' has no shapes to draw`. With a `[links]` table, Mermaid gains `click <id> href "<url>" _blank` lines and each linked SVG shape is wrapped in `<a xlink:href="<url>" href="<url>" target="_blank" rel="noopener">` (`REQ-TRS-LINK-002`). An unknown `<qname>` prints `error: element '<qname>' not found` on stderr, nothing on stdout, exit 1; `--out <file>` writes the file (creating parent directories). The same output is available through MCP `render_diagram {ref, format}`. See `syscribe help diagram`.
- **`diagram export --all`** (`REQ-TRS-VIS-032`, GH #339) writes every `Diagram` element to `<out-dir>/<qname path>.<ext>` (default `<model>/generated`, or `<model>/generated/<CONF-id>` with one `--config`; SVG unless `--format` says otherwise), in qualified-name order, and records what it wrote in `<out-dir>/.syscribe-generated`. Only files whose content changed are rewritten. A file is removed only when that record names it, no diagram renders it any more, it is a plain file inside the directory and no `svgFile:` names it; anything else in the directory is left alone, and a directory that contains the model is refused. A hand-authored diagram, a kind with no mapping in the format and a companion picture print `skipped: …`; any other render failure prints `error: …`, keeps the diagram's file, removes nothing and exits 1. `--check` writes nothing and exits 1 listing each file that `differs`, is `missing` or is `left over`, and each failure, with the command that regenerates the directory; this repository runs it on `model_gti/generated`. The output is the same bytes on every machine and checkout location: text is measured with Liberation Sans advance widths compiled into the tool (metric-compatible with the Helvetica and Arial at the head of the SVG `font-family`), never with the installed fonts, and a PlantUML style `!include` is written relative to the file. `--check` and `--out-dir` without `--all`, and `--all` with a qname or `--out`, are usage errors.
- **`render <diagram_path>`** prints the diagram embedded in one `Diagram` element (addressed by file path) with element links injected: the ```` ```mermaid ```` block plus `click` directives for `diagramKind: Mermaid`, otherwise the embedded ```` ```svg ```` block with `<a href>` wrappers. It does not generate a diagram.
- **`plantuml`** generates PlantUML `.puml` source from `Diagram` elements — batch (every `pumlMode: companion` diagram) or a single `<qname>`; `--output -` writes to stdout, `--dry-run` previews paths. **`plantuml render`** invokes PlantUML on the companion `.puml` files and writes `.svg` alongside, resolving the engine via `--jar` → `[plantuml] jar` in `.syscribe.toml` → `PLANTUML_JAR` → `plantuml` on `PATH`. See `syscribe help plantuml`.
- **`export-html`** embeds each `Diagram` by the first applicable rule of `REQ-TRS-VIS-010` as `REQ-TRS-VIS-016` reduced it: an IR with shapes drawn by the SVG writer (from its pins, or laid out by the embedded ELK), else a companion SVG, else a PlantUML-rendered `.svg`, else a placeholder naming the diagram, its kind and subject.

---

## Searching

### Fuzzy search (`find`)

`find` searches element names, IDs, and documentation bodies. Results are ranked by relevance.

```
$ syscribe -m model_auto/ find throttle

# Search: `throttle`

| Score | Qualified Name | Type | Excerpt |
|---|---|---|---|
| 65 | System::Actuators::ThrottleActuator | PartDef | DC motor-driven electronic throttle body... |
| 65 | System::Sensors::ThrottlePositionSensor | PartDef | Dual-track potentiometric throttle position sensor... |
| 65 | System::Software::ThrottleControl | PartDef | Electronic throttle control (ETC) software component... |
| 50 | Requirements::Safety::REQ-ENG-SAFE-005 | Requirement | Throttle close command shall be verified by position feedback... |
| 50 | Safety::FMEA::FMEA-ENG-001::FM-ENG-001 | FMEAEntry | Throttle plate stuck open at >20 % position |
| ...  | | | |
```

### Look up by external reference

`extref <ref>` finds elements that represent an external artifact via the optional [`extRef`](../format/spec.md) common field — a requirement in DOORS Next, an element in a SysML tool, a ticket. Matching is exact on the whole reference value; all matches are returned (a duplicate `extRef` warns `W028`). It exits non-zero when nothing matches.

```
$ syscribe -m model/ extref "DNG:4521"

# extRef: `DNG:4521`

| Qualified Name | Type | id |
|---|---|---|
| System::Powertrain::Engine | PartDef |  |

1 match(es)

$ syscribe -m model/ extref "DNG:4521" --json   # machine-readable array
```

### List elements by type (`list`)

The type argument is any element type's canonical name — exactly the `type:` value an author writes (`Requirement`, `PartDef`, `Zone`, `Conduit`, `TestPlan`, …), matched case-insensitively. Every type in the inventory is accepted, and `show`/`list` label each element with the same name.

```
$ syscribe -m model_auto/ list Requirement

# Requirement elements (14)

| Qualified Name | Name / ID | Supertype / TypedBy | File |
|---|---|---|---|
| Requirements::Performance::REQ-ENG-PERF-000 | Engine ECU shall meet response time and fuel efficiency targets | — | model_auto/Requirements/Performance/REQ-ENG-PERF-000.md |
| Requirements::Performance::REQ-ENG-PERF-001 | Throttle position shall track pedal demand within 50 ms | — | model_auto/Requirements/Performance/REQ-ENG-PERF-001.md |
| ...
```

Scope to a namespace with an optional second argument:

```
$ syscribe -m model_auto/ list PartDef System::Software

# PartDef elements in `System::Software` (7)

| Qualified Name | Name / ID | Supertype / TypedBy | File |
|---|---|---|---|
| System::Software::CANSecurityModule | CAN Security Module | — | model_auto/System/Software/CANSecurityModule.md |
| System::Software::DiagnosticSecurityLayer | Diagnostic Security Layer | — | model_auto/System/Software/DiagnosticSecurityLayer.md |
| ...
```

Filter by free-text `tags:` with `--tag` (repeatable; orthogonal to the feature model):

```
$ syscribe -m model/ list Requirement --tag smoke
```

Filter by lifecycle status and safety integrity level, and emit machine-readable JSON:

```
$ syscribe -m model/ list Requirement --status approved   # keep only status: approved
$ syscribe -m model/ list Requirement --sil 4             # silLevel: 4 (integer, stringified)
$ syscribe -m model/ list Requirement --sil D             # asilLevel: D — one flag covers SIL and ASIL
$ syscribe -m model/ list Requirement --has-wcet          # only requirements with a wcet: timing claim
$ syscribe -m model/ list Requirement --status draft --json
```

- **`--status <s>`** keeps only elements whose `status:` equals `<s>` exactly.
- **`--sil <v>`** keeps only elements whose `silLevel:` (integer) stringifies to `<v>` **or** whose `asilLevel:` equals `<v>`. A single flag covers both IEC 61508 SIL and ISO 26262 ASIL.
- **`--has-wcet`** keeps only elements that declare a non-empty `wcet:` timing claim — pair it with the `W029` check ("WCET claimed but not measured", see [validation rules](../validation/rules.md)) to audit which timing claims are backed by an `L5`/timing-tagged test.
- **`--json`** emits a JSON array of the (filtered) elements — each object carries `qualifiedName`, `type`, `name`, `id`, `status`, `silLevel`, `asilLevel`, `wcet` (absent fields are `null`). All filters above apply to the JSON output too, and compose (AND) with `--tag`, `--feature` and the `--config` lens.

Filter by [custom fields](../model-guide/custom-fields.md) with `--where` (also accepted by `ls` and `find`; repeatable, ANDed):

```
$ syscribe -m model/ list PartDef --where custom.supplier=Bosch      # exact (a list field: any element)
$ syscribe -m model/ list PartDef --where custom.costCenter=~^PWT    # regex (substring fallback)
$ syscribe -m model/ list PartDef --where custom.partNumbers~=A-1001 # list membership
$ syscribe -m model/ find . --where custom.supplier                  # presence
```

Filter by a stereotype's tagged values with `meta.<Def>.<key>` (REQ-TRS-META-020). `<Def>` is a qualified name or the last segment; a declared default counts as a value:

```
$ syscribe -m model/ list PartDef --where 'meta.SafetyCritical.integrity>=2'   # < <= > >= need a number
$ syscribe -m model/ list PartDef --where meta.Regulatory.status=unverified    # = != =~ ~=
$ syscribe -m model/ list PartDef --where meta.Safety.goal                      # a value is present
$ syscribe -m model/ list PartDef --where meta.Safety                           # the stereotype is applied
$ syscribe -m model/ list PartDef --metadata Safety --metadata '!Optional'      # repeat = and; A,B = or; ! = not
```

An element without the stereotype or the value never matches, `!=` included. `--metadata` names that are no `MetadataDef` of the model and that no element applies are a usage error. `ls`, `find`, `digest` and `stats` take the same `--where`, and `list --json` carries each element's applications as `metadata: [{def, values, defaulted}]`.

Stereotype **profiles** and the standard library are configured in `.syscribe.toml` (REQ-TRS-META-031, -032):

```toml
[metadata]
profiles = ["Profiles::Regulatory"]   # packages with `profile: true`: their constraints and autoApply rules apply
stdlib   = true                       # add the built-in StdMetadata package (Safety, Optional, Regulatory, …) even if unused
```

`StdMetadata::…` is also added automatically whenever an element refers to it. This is separate from `[profiles.<name>]`, the *severity* profiles chosen with `validate --profile`.

For `custom.` predicates, `=`, `=~`, `~=` and the bare presence form are the **only** operators. Any other spelling — `!=`, `==`, a bare `~`, `>`, `<`, `>=`, `<=` — is a usage error (exit `1`, a message listing the supported forms, nothing on stdout) rather than a predicate that silently matches nothing.

---

## Expression evaluation (`eval`)

```bash
syscribe eval '<expression>' [--set name=value]... [--unit <unit>] [--json]
```

Evaluates one expression of the execution engine's typed, dimension-checked language (GH #273): numbers with units (`50 ms + 1 s` is `1.05 s`, `3 V * 2 A` is `6 W`), booleans, strings and enumeration literals; `+ - * / %`, comparisons, `and`/`or`/`not` (short-circuit), `if … then … else …` and `abs min max sqrt floor ceil round pow`. Adding incompatible dimensions or comparing a time with a plain number is an error, as is an unbound name, division by zero or a non-finite result. `--set` binds names (`50ms`, `true`, `'text'`, `Enum::lit`); `--unit` converts a numeric result. The command reads no model and is deterministic; it exits `1` with a message on stderr for any error. See `syscribe help eval`.

## Constraint checking (`constraints`)

```bash
syscribe -m <root> constraints check [--json] [--strict] [--config <CONF-id> | --all-configs] [--set <qname.feature>=<value>]...
```

Evaluates every `Constraint` usage and every `requires:`/`assume:` clause against Attribute values, default bindings, Configuration parameters and `--set` overrides (GH #274). Exit `0` all hold, `2` one failed (or, with `--strict`, one is unresolved because an input has no value), `1` usage. 

```bash
syscribe -m <root> constraints calc <CalculationDef> [--config <C>] [--set name=value]... [--json]
syscribe -m <root> constraints sweep --param name=<lo>..<hi>:<step> [--param …] [--config <C>] [--set …] [--show '<expr>'] [--json]
```

`calc` evaluates a `CalculationDef` body with its parameters from `--set` or their defaults and prints the result in SI base units. `sweep` evaluates the whole check set over a grid of parameter ranges (`3..7:1`, `1000kg..2000kg:250kg` or a list `1,2,5`; Cartesian product for several `--param`s; at most 5000 points) and tabulates the pass/fail/unresolved/error counts per point, with an optional `--show` expression: a trade-off sweep across values; it reports, it does not gate. A calculation composes: a `CalculationDef` qualified name in a `body:`, a `bindingConnections` `right:` or a `parameterConstraints` expression evaluates that calculation in the same environment, and `Calc::Name(param = value, …)` calls one with arguments; a cycle is an error naming the chain. See `syscribe help constraints`.

## State-machine IR (`compile`)

```bash
syscribe -m <root> compile <StateDef> [--config <Configuration>] [--json]
```

Lowers a `StateDef` to the intermediate representation that simulation, coverage, mutation and SCXML export read (GH #278): flat state and transition tables in document order, variable slots, resolved and parsed guards, and a source pointer on every node; the BLAKE3 hash of the canonical JSON identifies the machine in recorded evidence. A machine whose guards or actions use `{{Features::...}}` placeholders needs `--config <Configuration>` (a stored `Configuration` id/qname) to resolve them; without it lowering fails. Exit `1` on an unknown option or missing argument; exit `2` with the diagnostics (E882–E885, W933, W076) when the machine cannot be lowered. See `syscribe help compile` and `docs/design/state-machine-execution-semantics.md`.

## State-machine simulation (`simulate`)

```bash
syscribe -m <root> simulate <StateDef> --do "send Cmd::Open; advance 3 s; set level=5" [--config <Configuration>] [--strict] [--json]
```

Lowers the machine (`compile`) and runs a script on the interpreter (GH #279): SCXML run-to-completion (eventless work, then the internal queue, then one external event; deeper states preempt ancestors; exit, then transition content, then entry; parallel regions in lock step) with the SysML v2 / KerML change trigger (`when`, edge-triggered false→true, armed on state entry, one signal per arming) and time trigger (`after`, on a virtual clock that moves only on `advance`). Prints every microstep with the states exited and entered, actions and variable changes; `--json` adds the machine hash, final configuration and variables. An unbound name, a type or dimension error, a missing payload field or more than 1000 microsteps in one macrostep stops the run (exit `2`). `--strict` makes unhandled events and equal-priority conflicts errors: two enabled transitions out of one state (even to the same target); two transitions of different parallel regions whose exit sets overlap, so only document order would choose (a deeper source preempting an ancestor's is a defined priority, not a tie); and two transitions taken together that assign the same variable, whose result would depend on region order. `--config <Configuration>` resolves `{{Features::...}}` placeholders, as for `compile`; a machine that uses them fails without it. 

```bash
syscribe -m <root> simulate <TestCase|StateDef> [--scenario <title>] [--trace] [--record [--run <id>] [--config <C>]] [--json]
```

With a `TestCase` (or a machine, meaning every scenario `TestCase` whose `subject:` it is) `simulate` runs the Gherkin scenarios (GH #280) over a closed step vocabulary: `Given <machine> is in state <state>`, `Given <variable> is <expression>`, `When <event> is injected [with <field> = <expression>, …]`, `When <variable> becomes <expression>`, `When <duration> elapses`, `Then <machine> is in state <state>`, `Then <boolean expression>`, and the action steps `Then action <A> ran`, `Then action <A> did not run`, `Then action <A> ran <n> time[s]` and `Then the actions <A>, <B> ran in this order` (GH #635: judged over the actions run since the latest group of consecutive `When` steps, or over the whole run with `since the start`; effects, entry, exit and do actions at any depth and the `ActionDef`s an executable action performs all count; a name the machine never runs is an `error`). A step outside it is `E886` and an `error` verdict. `Scenario Outline` rows expand to `<title> [row N]`; each scenario is `pass`, `fail` or `error`; exit `2` unless all pass. `--record` writes the verdicts as session-log evidence in the results sidecar (so `trace`, `matrix`, `audit` and the safety case see them) and the traces under `.syscribe/traces/`. `--coverage` adds measured coverage (GH #281) merged over the scenarios run: states, transitions (uncovered ones listed by trigger and guard), transition pairs, guard and `when` conditions (each atomic condition both true and false, with a unique-cause MC/DC demonstration for multi-condition expressions), timers (each `after` both fired and cancelled) and requirements verified by a fully passing TestCase; `--min-states`, `--min-transitions` and `--min-guards` gate the exit code. This is measured coverage and replaces the traceability proxy of `behavioral-coverage` for machines that have scenarios. See `syscribe help simulate`.

## Action flows

`compile`, `simulate` (script, scenarios, `--coverage`, `--record`) and `mutate` also take an executable `ActionDef` (GH #276): token semantics, a closed Gherkin vocabulary, node/edge/decision/loop/guard coverage with the gates `--min-nodes`, `--min-edges`, `--min-guards`, and mutation of successions, guards and assignments. See `docs/model-guide/action-flows.md`.

## Fault-injection campaign (`inject`)

```bash
syscribe -m <root> inject <composite|TestCase> [--ft <FaultTree>] [--max-order <N>] [--fmea <FMEASheet>] [--report-only] [--json]
```

Runs the `@invariant` scenarios of a composite under every single fault (the `injection:` of FMEA rows and fault-tree events) and, with `--ft`, every minimal cut set of a fault tree up to `--max-order`, and reports which fault sets the design survives (GH #306). The invariants must hold without faults first; a defeated invariant exits 2 unless `--report-only`. The report also lists the FMEA rows that were exercised and those that have no fault model. See `syscribe help inject` and `docs/design/fault-injection.md`.

## Mutation analysis (`mutate`)

```bash
syscribe -m <root> mutate <StateDef|TestCase|composite> [--part <name>] [--min-score <percent>] [--record] [--strict] [--json]
```

Judges the quality of a machine's scenarios by seeding one fault at a time into its IR (GH #282): negated guards and `when`s, relational-operator and literal changes, retargeted and removed transitions, removed actions, an assignment replaced by a self-assignment, scaled `after` delays and swapped transition order. The model files are never modified. A mutant is killed when any scenario then fails or errors, survived when none does, and not exercised when its traces are identical and no scenario reaches the mutated element (counted and listed separately, never in the score). Two kinds of equivalent mutant are kept out too (GH #315): two transitions whose guards cannot both hold (`x <= 850` / `x > 850`, `s.p >= p` / `s.p < p`) are never swapped, and the swap is listed as `skipped: guards disjoint`; a literal shift of `v OP c` that no value of `v` separates from the original (with `v` only ever on a grid such as multiples of 50, `v <= 850` and `v <= 851` select the same values) is reported as *equivalent-suspect*, not as a survivor. The score is killed ÷ (killed + survived) over the exercised mutants; `--strict` runs the scenarios in strict mode so removing a deliberate ignore transition is killed; survivors are listed with the mutation, its location and the scenario that came closest; `--min-score` gates the exit code. It is the objective check on scenarios written by an LLM. See `syscribe help mutate`.

## Knockout screens (`knockout`)

```bash
syscribe -m <root> knockout [<Elem>.<attr> | <Feature>.<param>]... [--under <pkg>] [--config <C> | --all-configs] [--detectors constraints,budgets,params,scenarios] [--findings] [--rings near|far|all] [--slack] [--min-score <pct>] [--record] [--json]
```

Finds the design values nothing in the model checks (GH #585, `ADR-SYS-KNOCKOUT-001`): each value a value reference can name, and each feature parameter, is changed in memory on a fixed decimal ladder (near ±10 %, far ×2/×0.5 and range bounds, knockout 0/−v; booleans negated, enumerations every other literal) and graded by which checks notice — constraints, budgets, the Configuration's `parameterConstraints:`, the executable scenarios whose subject reads it, and with `--findings` the validation findings. Grades: `killed`, `loose`, `exported`, `mentioned-only`, `unnoticed`, `not-screened`; each row lists the detectors with the first flipping probe, the bracket (`--slack` bisects it) and unwired literal copies in machines, scenario steps and linked constraints. The model files are never written; `--record` keeps hash-checked grades in `.syscribe/knockout.json`, which `validate` (`W333`, opt-in `[references] knockout = true`), `refs`, `trace` and `requirement-coverage` read. `--min-score` gates (exit 2). See `syscribe help knockout` and `docs/model-guide/knockout.md`.

## Executable evidence (`requirement-coverage`, `exec-coverage`)

```bash
syscribe -m <root> requirement-coverage [<REQ>...] [--config <C>] [--min-executable <pct>] [--require <REQ>]... [--min-states|--min-transitions|--min-guards|--min-score <pct>] [--mutate] [--json]
syscribe -m <root> exec-coverage [<element>...] [--config <C>] [--min-modelled <pct>] [--require <element>]... [--mutate] [--json]
```

Run the scenarios of every active executable TestCase in-process and report the evidence (GH #333, #344, spec §12.12): per requirement a verdict (`executable`, `executable-weak`, `descriptive-only`, `unverified`, `not-applicable`, and `budget-pass`/`budget-fail` for an analysis requirement graded by its `budgetChecks:`) with its scenarios, the coverage of the machines that carry it and their mutation scores (recorded by `mutate --record`, or computed with `--mutate`); per software/hardware element whether it is executable, modelled or not, the scenarios that exercise it and its requirements by verdict. A scenario verifies its TestCase's `verifies:`, narrowed by `@verifies` tags. Gates exit 2. See `syscribe help requirement-coverage`, `syscribe help exec-coverage` and `docs/model-guide/executable-evidence.md`.

## SCXML export (`export-scxml`)

```bash
syscribe -m <root> export-scxml <StateDef> [--output <file>]     # no --config: placeholder machines cannot be exported
syscribe -m <root> simulate <StateDef> --do "<script>" --crosscheck <engine>
```

Writes a W3C SCXML document equivalent to the machine (GH #283): substates, `<parallel>` and `<final>`; variables as an ECMAScript `<datamodel>` of SI base-unit numbers; `after` as `<send delay>` with `<cancel>` on exit; `done` as `done.state.<id>`; a `when` change trigger as an `armed_<id>` flag plus a raised `signal.<id>`, because SCXML eventless transitions are level-triggered while the SysML v2 observation is one-shot. Behaviour references, `doAction` and attribute paths have no SCXML form: they are written as comments and listed as `note:` lines. `--crosscheck` runs the document with an external engine (`[scxml.engines.<name>] command` in `.syscribe.toml`, or the command itself; stdin/stdout JSON contract in `syscribe help export-scxml`) and reports any step where its active states differ from syscribe's. No engine is bundled. `export-scxml` has no `--config`: a machine that uses `{{Features::...}}` placeholders cannot be exported and fails with `E882`/`W933` (exit `2`); an unknown option or missing argument exits `1`.

## Safety mechanisms (`mechanisms`)

```
syscribe -m <root> mechanisms [--json] [--uncovered]
```

Lists each `SafetyMechanism` with what it covers, its coverages, reaction time, safe state and allocation; `--uncovered` lists the FMEA rows no mechanism covers. See `syscribe help mechanisms`.

## Standards compliance (`compliance`)

```
syscribe -m <root> compliance --standard aspice|iso26262|iso21434 [--config <C>] [--json] [--fail-on-missing]
```

Per process area, the expected work product and how many matching elements are present and approved (`complete` / `partial` / `missing`). A `[standards.<name>]` table in `.syscribe.toml` replaces the built-in items (selectors: `type`, `reqClass`, `reqDomain`, `tag`, `testLevel`; strictly validated; retired/superseded elements are not counted). See `syscribe help compliance`.

## Coverage roll-up (`coverage tree`)

```
syscribe -m <root> coverage tree <req> [--plan <TP-id>] [--config <id>] [--json]
```

Shows how well a requirement and every requirement derived below it is verified: per node the leaf counts (`leaves 1/3 active, 1 planned`), the number of direct verifying TestCases and a verdict glyph (`●` complete, `◐` partial, `○` nothing). Roll-up never replaces a parent's own test: a parent whose leaves are all verified but which has no direct test shows `◐`. `matrix --rollup [--json] [--tag] [--status] [--config]` lists the same roll-up for every requirement at once (own coverage, coverage below it, verdict, rule applied) with a per-`reqClass` footer. How a parent is judged complete is set by an optional `[coverage]` table in `.syscribe.toml` (`default` and ordered `[[coverage.rule]]` entries selecting by `reqClass`, `requirementKind`, `status`, `tag`, `asil`, `cal`, `sil`, `stereotype` (stereotype selectors, any of — `"Safety where integrity >= 2"`; REQ-TRS-META-053); `parent_rule` = `direct` | `rollup` | `both`, default `both`; a requirement without a `requirementKind` or `status` never matches that selector, and unknown kind/status values are errors; note a `status` rule can start to loosen a rated requirement when it moves to that status). Loosening an integrity-rated requirement (ASIL/CAL/SIL) is a configuration error. See `syscribe help coverage`. `--plan` / `--config` evaluate the tree on the plan / configuration lens (a root outside the lens exits `1`). Exit `1` when `<req>` does not resolve to a requirement (in the lens) or the policy is invalid.

## Run history (`ingest-results --run`, `results`)

```
syscribe -m <root> ingest-results --format junit --run SW-0.9.0-rc3 report.xml
syscribe -m <root> results runs [--json]
syscribe -m <root> results diff <runA> <runB> [--json] [--fail-on-regression]
```

A records-like ingest also keeps its slim records (key, verdict, measurements, hashes, finish time), measurements included, in the run's own file `.syscribe/runs/<run>.json` (`results-history.json` is the index: verdict maps, sources, time and a record count), and `trade-study --run <id>` reads them. The history is bounded: only the newest `[results] keep_run_records` runs (default 20, `0` keeps none) keep their records; an older run's file is deleted, ingest says so, and the run keeps its verdicts (`results runs` shows `records dropped`; `results diff` still compares it). `[results] runs_dir` (relative to the model root, or absolute; default `.syscribe/runs`) moves the run files, for instance out of the model repository; the index stays in `.syscribe/`, and the agent policy treats the moved directory as part of the evidence sidecar (`sidecar_writers`, `sidecar_audit`) while protecting it takes a `protected_paths` entry of its own (`syscribe help policy`). `results failures [--json]` lists the failing, skipped and flaky functions of the latest ingest with the retained JUnit message and time. After a function-level ingest a summary line reports how many `testFunctions` of active TestCases were missing from the report and how many were skipped. `--results-as-of <run>` (a global option, anywhere on the command line) makes the evidence-reading commands use a retained run's verdicts instead of the latest sidecar. `--run` additionally retains the ingest under a run identity in `.syscribe/results-history.json` (the `results.json` sidecar is unchanged); without it nothing is retained. `results diff` reports regressions (failing in B, not in A — including tests new in B), fixed, still failing and other changes; `--fail-on-regression` exits 1 on a regression. `trace` lists, under its "Verified by" table, each failing verifier's function with the retained JUnit message and time, and `safety-case` adds the same as "Failure details" (`failureDetails` in JSON). Per-configuration verdicts: `ingest-results --config CONF-X` keeps results per Configuration (see above); `results runs` shows the per-configuration counts, `results failures [--config C]` lists failures per configuration, and `results diff` names a changed test `<test> @ <config>`.

### Evidence transfer across variants (`results transfer`)

```
syscribe -m <root> results transfer --config <CONF-id> [--test <TC-id>] [--json]
```

With `[results] transfer = "report" | "credit"` in `.syscribe.toml` (default `off`; `ADR-SYS-EVXFER-001`), a record ingested for one Configuration (`ingest-results --config CONF-A`, which stamps each record with the hash of its TestCase's verification slice) counts for another Configuration whose slice of the same TestCase hashes identically now. `report` shows transferred verdicts without coverage credit; `credit` counts a transferred pass carrying `provenance.build.commit` (and `provenance.environment` under `runsOn:`). A transferred failure always counts; `blocked`/`not-run`/`ignored`/`waived` records, staged Configurations, a TestCase not in the target's projection or with `transferable: false`, integrity above `transfer_max_asil`/`_sil`/`_dal` (default `C`/`3`/`B`) and a direct record of the target are refused. Readers mark it: `trace` `[pass, transferred from CONF-A]`, `matrix` `passing*` (`✓*`), `show`, `testplan`, `requirement-coverage`, `results failures`, `W615`; JSON `transferredFrom`, `direct: false`. `results transfer` lists every candidate for `<CONF>` with its state and reason (read-only; MCP `results_transfer`). `W618` flags slice-identical records that disagree, `W619` a malformed setting. `baseline create --no-transferred` excludes transferred evidence from a release's readiness snapshot. See [Evidence transfer](../model-guide/evidence-transfer.md).

### Global evidence in a product line (`results attach`)

```bash
syscribe -m <root> results attach --config <CONF-id> [--test <TC-id>]... [--dry-run] [--skip-refused] [--json]
```

With transfer on (`ADR-SYS-EVXFER-002`), a result ingested without `--config` counts for a Configuration only when the TestCase's verification slice is the same in every complete Configuration that contains it; otherwise its `pass`/`waived` verdict is withheld (`[unknown; global pass withheld: slice varies (<member>)]`, `matrix --json` `globalWithheld`, `W620`), and failures always count. `results transfer --config` lists each global result under `global` as `counted` or `withheld`. A config-less `ingest-results` into a model with two or more complete Configurations prints one `notice:` line on stderr (exit status unchanged). `results attach` moves the global evidence of the named TestCases (all by default) into `<CONF>`'s section as a `--config` ingest would, stamping each record's slice; a stale record (`W091`), a TestCase not in the projection, a function another TestCase also names and a key `<CONF>` already holds are refused, and any refusal writes nothing (exit 1) unless `--skip-refused`. See [Evidence transfer](../model-guide/evidence-transfer.md#global-evidence-in-a-product-line).

## Large-model overview & search (`stats`, `digest`, `search-text`, `summarize`, `topics`, `clusters`)

Six read-only commands for getting oriented in a model too large to read file by file — typically an LLM agent facing tens of thousands of requirements. All are deterministic and offline (no network, no embeddings), accept the `--config <C>` projection lens, and have a `--json` form (each is also an MCP tool of the same name, `search-text` as `search_text`). Run `syscribe help <command>` for every option.

```bash
syscribe -m <root> stats [--json] [--group-by <facet>] [--where <predicate>]... [--status <s>] [--tag <t>] [--config <C>] [--package-top-n <N>]
syscribe -m <root> digest [--json] [--limit <N>] [--offset <N>] [--where <predicate>]... [--status <s>] [--tag <t>] [--config <C>]
syscribe -m <root> search-text <query> [--json] [--limit <N>] [--type <T>] [--status <s>] [--config <C>]
syscribe -m <root> summarize [--json] [--scope <qname>] [--depth <N>] [--no-cache] [--config <C>]
syscribe -m <root> topics [--json] [--top <N>] [--type <T>] [--config <C>]
syscribe -m <root> clusters [--json] [--k <N>] [--type <T>] [--config <C>]
```

- **`stats`** — the shape of the requirement population in one call: histograms by `status`, `reqDomain`, `silLevel`, `asilLevel`, top-level package and `tags`, plus coverage (verified / unverified leaves / parents missing an integration test) and orphan rollups. `--group-by <facet>` crosses one facet with the package; `--where`/`--status`/`--tag` narrow the facet and orphan sets (coverage always reflects the full active model, so it agrees with `matrix`).
- **`digest`** — the "dump the slice" companion to `stats`: one ~30-token row per Requirement (`id`, `name`, `status`, `reqDomain`, `sil`/`asil`, one-line text, `verified`), NDJSON by default, `--json` for a `{total, offset, rows}` page; page with `--limit`/`--offset`.
- **`search-text`** — ranked full-text search (Okapi BM25) over element body + name, best-first with a snippet; use it to find elements by what they *say* (`find` matches identifiers). `--limit` defaults to 10.
- **`summarize`** — a bottom-up per-package rollup: requirement count, status split, an "about" line of distinctive terms and a few representative one-line extracts, nested through the hierarchy. Extractive, not an LLM summary; each package's fields are cached by content hash under `<root>/.syscribe/cache/summaries.json` (`--no-cache` recomputes). `--scope` restricts to one package subtree (unknown → exit 1).
- **`topics`** — per package, the TF-IDF terms that distinguish it from the rest of the corpus (`--top`, default 10; `--type`, default `Requirement`).
- **`clusters`** — cross-package themes: k-means over TF-IDF cosine similarity with a fixed, reproducible initialisation (`--k`, default `min(8, n)`; `--k 0` → exit 1).

```bash
syscribe -m model/ stats --group-by status
syscribe -m model/ digest --status approved --limit 100
syscribe -m model/ search-text "flight controller failover" --limit 5
syscribe -m model/ summarize --scope Requirements --depth 2
syscribe -m model/ topics --top 5
syscribe -m model/ clusters --k 6 --json
```

---

## Variability (product lines)

The variability dimension is **opt-in**: it stays dormant unless the model declares a `FeatureDef` and links something to it. See the [validation rules](../validation/rules.md) (E209, W015) and §9 of the format spec.

`appliesWhen:` conditions any element (including a `TestCase`) on a boolean expression over `FeatureDef` qualified names — `and` / `or` / `not` / parentheses, with a bare QName or a list (AND) also accepted:

```yaml
appliesWhen: "Features::CortexM and Features::Mpu"
appliesWhen: "not Features::Smp"
```

A `TestCase` *runs in* a `Configuration` iff its `appliesWhen:` is satisfied by that configuration's `features:` selections (no `appliesWhen:` ⇒ runs everywhere). There is no `runsIn` field.

### Single-file feature models — `type: FeatureModel`

A `FeatureDef`-per-file layout doesn't scale well to a large feature tree. `template FeatureModel` prints a ready-to-fill skeleton for the additive, opt-in alternative: one file whose `featureTree:` is a **flat**, dot-named list, exploded into ordinary `FeatureDef` elements before validation — every other command (`validate`, `feature-check`, `matrix`, `configure`, `--config`) treats the result identically to a hand-authored multi-file tree.

```
$ syscribe -m model_auto/ template FeatureModel
```

```yaml
type: FeatureModel
name: Features
featureTree:
  - name: Platform
    mandatory: true
    groupKind: alternative
  - name: Platform.CortexM        # dotted path, relative to this sheet → Features::Platform::CortexM
    groupKind: optional
crossTreeConstraints:             # requires:/excludes: as one reviewable section (inline still works too)
  - feature: Wdt
    requires: [Platform.CortexM]
parameterConstraints:             # §9.7 cross-feature numeric constraints, now also directly on the sheet
  - id: PC-EXAMPLE
    expression: "Features::Wdt.timeoutMs <= 5000"
    severity: error
```

`id:` is optional on a `featureTree:` entry (unlike a plain per-file `FeatureDef`, where `E201` still requires one): omitted, it's derived from the entry's own dotted `name:` — `Platform.CortexM` → `FEAT-PLATFORM-CORTEXM` — assigned exactly as if hand-typed, so a grammar-invalid or colliding derived id is the ordinary `E006`/`E101`, no new code. An explicit `id:` always wins over derivation.

New findings specific to this form: `E231` (an entry has no `name:`, or its dotted path has an empty segment), `E232` (two entries resolve to the same qname), `E233` (a `crossTreeConstraints:` entry is malformed or its `feature:` doesn't resolve within the same sheet), `W048` (`featureTree:`/`crossTreeConstraints:` declared on anything other than `type: FeatureModel`, or `parameterConstraints:` misplaced likewise). See §9.6a of the format spec for the full reference.

### Coverage matrix

`matrix` emits a Requirement × Configuration grid. Columns are the model's `Configuration` elements; cells are covered (`✓`), gap (`✗`), or N/A (`—`, requirement not active in that variant):

```
$ syscribe -m model/ matrix
$ syscribe -m model/ matrix --json            # structured grid (schemaVersion, columns, rows, coverage)
$ syscribe -m model/ matrix --tag safety      # filter rows by tag
$ syscribe -m model/ matrix --status approved # restrict rows to requirements whose status: equals approved
$ syscribe -m model/ matrix --gaps-only       # keep only rows with at least one gap cell
$ syscribe -m model/ matrix --linked-only     # ignore ingested results: covered cells stay ✓ (today's linked-only view)
$ syscribe -m model/ matrix --features        # Feature × Configuration grid (which feature ships in which product)
```

- **`--status <s>`** restricts the requirement ROWS to those whose `status:` equals `<s>` (text and `--json`).
- **`--gaps-only`** drops rows that are fully covered or all-N/A, keeping only rows with at least one `gap` cell (text and `--json`).
- **Executed evidence (W010 results).** When a results sidecar (`<model_root>/.syscribe/results.json`, produced by [`ingest-results`](#validation)) is present, `matrix` reflects *executed-and-passed* evidence by default. Each covering TestCase is given an aggregate verdict over its `testFunctions[].function` (`Pass` if all passed, `Fail` if any failed) — or, when it declares **no** `testFunctions:` at all, over its Gherkin scenario titles against any `session-log`-ingested verdicts instead (issue #113); `Unknown` when neither source has anything recorded, or coverage is only partial. A covered cell then becomes `✓` when at least one covering active TestCase that runs in that configuration passed, or `▣` (**covered, not passing**) when a linked TestCase runs there but none passed. The legend gains `▣ covered, not passing` and `--json` cells report `"passing"` vs `"covered"` (in addition to `"gap"`/`"na"`). With **no sidecar**, or under **`--linked-only`**, covered cells stay `✓` and the `--json` cell value stays `"covered"` exactly as before. The coverage-% footer always counts *linked* coverage (covered = linked), unchanged.
- Every run prints a **coverage footer**: per-configuration and overall `covered / applicable`, where `applicable = covered + gap` (N/A excluded) and the percentage is `covered*100/applicable` rounded to one decimal (`n/a` when nothing is applicable). Under `--json`, the same numbers appear in a `coverage` object: `{ "perConfig": { "<cfgId>": {"covered":N,"applicable":M,"pct":P}, ... }, "overall": {"covered":N,"applicable":M,"pct":P} }` (`pct` is `null` when `applicable == 0`). Coverage is plain/unweighted — SIL-weighted coverage is a planned follow-up.

With no feature model present, `matrix` prints a notice and falls back to a flat requirement/testcase view (exit 0); `--status`, `--gaps-only` and the coverage footer still apply. `matrix --features` swaps the rows for `FeatureDef`s and the cells for selected (`✓`) / not-selected — the product map complementing the Requirement × Configuration view.

`refs <CONF-id>` additionally lists the `TestCase`s that run in a given configuration.

### Feature-model check

`feature-check` runs holistic feature-model validation that is deliberately kept out of the per-element `validate` pass — `requires`/`excludes` resolution and satisfaction, dead/always-on optional features, `derivedFrom:` cycles, driven-parameter ranges (`drives:`, or a deprecated `bindTo:`; `E202`), cross-tier `requires:`/`excludes:` against the consolidated `subConfigurations:` selections (`ADR-SYS-HPLE-002`), `parameterConstraints` path resolution **and numeric evaluation** (`E221`/`W025` — a constraint violated by a configuration whose `appliesWhen:` holds), and orphan features (`W024`) (see the [validation rules](../validation/rules.md)):

```
$ syscribe -m model/ feature-check
$ syscribe -m model/ feature-check --json
```

Exit code is `0` when there are no errors and `1` otherwise; with no `FeatureDef` present it prints a notice and exits `0`. `feature-check` also flags **orphan features** (`W024` — a `FeatureDef` referenced by no `appliesWhen:` and selected by no `Configuration`, so it gates nothing and ships in nothing); gate it with `feature-check --deny W024`.

Add `--deep` for SAT-backed whole-configuration-space analysis (over a propositional encoding of the feature model — deterministic; uses batsat, a pure-Rust CDCL solver, in-process):

```
$ syscribe -m model/ feature-check --deep
$ syscribe -m model/ feature-check --deep --json
```

`--deep` detects **void** models (`E223`), **dead** features (`E224`), **false-optional** features (`W018`), and **invalid configurations** under full group/cardinality semantics (`E225`), reports **core** features, explains each unsatisfiability with a minimal conflict set, and proposes **diagnoses** (minimal correction sets — how to fix a void model). It comfortably handles ~500 features, covers the Boolean feature layer only (parameter satisfiability is out of scope), and skips with a notice above a feature-count guard (1000).

Related solver-backed capabilities:

```
$ syscribe -m model/ feature-check --count          # number of valid configurations the model permits
$ syscribe -m model/ feature-check --enumerate      # list every valid configuration
$ syscribe -m model/ feature-check --deep --prove <dir>   # write DIMACS CNF of each UNSAT finding (re-checkable)
$ syscribe -m model/ configure <Configuration>      # from a partial selection: satisfiable? forced/free features?
```

`configure` treats a `Configuration`'s `features:` as a *partial* selection (set features fixed, absent open) and reports whether it can be completed plus which features are **forced** or still **free** — a feature configurator. (`--prove` emits the externally-checkable DIMACS CNF; a DRAT refutation proof is deferred — batsat does not expose one.)

### Authoring a gate (`applies-when`)

Show, set, replace, or remove an element's `appliesWhen:` gate from the CLI:

```
$ syscribe -m model/ applies-when REQ-UAV-NAV-001                       # read: own + effective gate
$ syscribe -m model/ applies-when REQ-UAV-NAV-001 --json
$ syscribe -m model/ applies-when REQ-UAV-NAV-001 --set "FEAT-QUAD"
$ syscribe -m model/ applies-when REQ-UAV-NAV-001 --set "Features::Propulsion::Quad"
$ syscribe -m model/ applies-when UAV::Payload::Camera --set "FEAT-SURVEY or FEAT-MAPPING"
$ syscribe -m model/ applies-when REQ-UAV-NAV-001 --clear
$ syscribe -m model/ applies-when REQ-UAV-NAV-001 --set "FEAT-QUAD" --dry-run
```

With **no flag** the command is a read-only display: it prints the element's **own** gate and its **effective** condition — the own gate, or, when the element declares none, the gate **inherited** from its nearest ancestor package (transitive package conditioning), naming that package; an element gated nowhere is reported as always applying. This is the static condition; `why-active <element> --config <CONF>` evaluates it for one product.

The element is resolved by qualified name or stable id; each operand of the expression resolves to a `FeatureDef` by its **`FEAT-*` id or its qualified name** (interchangeably). The edit is **refused without writing** if the expression is malformed or has an unresolved operand (`E209`), or the placement is forbidden (`E228` — a `FeatureDef`, a `Configuration`, the model-root package, a package whose subtree contains features, or a path that already declares `appliesWhen:`). Only the `appliesWhen:` key changes; the rest of the file is preserved byte-for-byte.

After a successful `--set`, the **feature model is checked for bad configurations** (`feature-check --deep`: void model `E223`, dead features `E224`, invalid configurations `E225`); the command exits non-zero if any are found, so a gate is never applied on top of an unsound feature model. `--dry-run` previews and runs the same check without writing.

### Feature discoverability

Four commands answer "what features exist, what does each gate, and why is this element in this product?"

```
$ syscribe -m model/ features                              # the whole feature model as a tree
$ syscribe -m model/ features --json
$ syscribe -m model/ feature Features::Payload::Delivery   # one feature's card
$ syscribe -m model/ list PartDef --feature Features::DualFlightController   # elements gated by a feature
$ syscribe -m model/ why-active <element> --config <CONF>  # is this element active in this product, and why?
```

- **`features`** prints the feature tree (indented by namespace), each node showing its `groupKind`, `requires`/`excludes`, parameters, and a *selected in N/M configs* rollup. Dormant (notice, exit 0) when no `FeatureDef` is present.
- **`feature <qname>`** is a single feature's "card": its doc, group, constraints, parameters, the `Configuration`s that select it, and every element it **gates** (whose `appliesWhen:` names it). Unknown/non-feature argument → non-zero.
- **`list <type> --feature <F>`** restricts the listing to elements whose `appliesWhen:` names `F` — orthogonal to `--tag` and `--config`.
- **`why-active <element> --config <C>`** explains a projection: it prints the element's `appliesWhen:`, the config's selections of the referenced features, and a `Verdict:` line (`active` / `inactive` / `always active`). `--config` is required.

### Configuration lens (`--config`)

The repository is a **150% model** of the product line; `--config` projects it onto one variant (the **100% model**) and runs the command over only the active elements. The argument is a stored `Configuration` (id/qname) or an ad-hoc feature set; on a model with no feature model, `--config` must name a stored `Configuration` (the lens is then the identity) — anything else is a usage error rather than a silent whole-model fallback.

```
$ syscribe -m model/ list Requirement --config CONF-MPS2-WDT
$ syscribe -m model/ export --config 'Features::Mps2,Features::Wdt' --json
$ syscribe -m model/ validate --config CONF-MPS2-WDT     # certify THIS variant
$ syscribe -m model/ validate --all-configs              # gate every stored variant (CI)
$ syscribe -m model/ validate --all-configs --deny W015  # …and fail on any variant's W015 (per-variant gate)
$ syscribe -m model/ diff --config CONF-MPS2-WDT --config CONF-M0-BASE
$ syscribe -m model/ diff --config CONF-MPS2-WDT --config CONF-M0-BASE --all   # every parameter, not only those that differ
```

`diff` also lists the **parameters** whose effective value differs (GH #466): the value in each Configuration, where it came from (`own`, `inherited from …`, `default`, `fixed`, `derived`, `drives`, `bindTo`) and its unit, with `(not set)` for a variant that has none. Variants that select the same features but bind different values differ only there. `--json` adds `parameters:[{key, unit, differs, a, b}]` and the MCP `diff_configs` tool returns the same rows.

`validate --config` re-runs the full validation in the lens (coverage, traceability, safety; for a stored Configuration, its own findings and none of another Configuration's, even one with the same selection) **and** flags **escaping references** — an active element pointing at one inactive in the variant: structural → `E226` (error), traceability → `W019` (warning). The complementary `feature-check --deep` rules prove this can't happen in *any* valid configuration (`E227`/`W020`), and report dead elements (`W021`) and family-wide coverage gaps (`W022`).

### Materialising build flags (`build-config`)

`build-config` emits a `Configuration`'s resolved feature selection as build-system inputs (e.g. a flags file the firmware build consumes), so the model's product definition drives the toolchain.

```bash
syscribe -m model/ build-config --config CONF-MPS2-WDT [--format <fmt>] [--prefix <p>] [--no-validate]
syscribe -m model/ build-config --all-configs [--format json] [--prefix <p>] [--no-validate]
```

- **`--config <id>`** materialises one Configuration; **`--all-configs`** emits every stored Configuration.
- **`--format <fmt>`** chooses the output format (default `json`): `cmake` (`set(VAR value)`), `c-header` (`#define VAR value`), `makefile` (`VAR := value`), `env` (`export VAR=value`), `json` (`{"config": …, "vars": {…}}`) or `kconfig` (`CONFIG_VAR=y/n/value`). Any other value is a usage error (exit `1`). With `--all-configs` only `json` is valid (the output is always a JSON array); any other `--format` is a usage error (exit `1`).
- **`--prefix <p>`** prepends `<p>` to every emitted variable name (e.g. `--prefix APP_` turns `WDT_TIMEOUT_MS` into `APP_WDT_TIMEOUT_MS`).
- **`--no-validate`** skips the per-variant validation that otherwise runs first. That validation judges the named Configuration only: an error of the feature model itself, of the Configuration or of one it consolidates (`subConfigurations:`) stops the build with exit `1` and no output; an error of another Configuration does not (GH #631). With `--all-configs` a feature-model error stops the command before any output, while an error of one Configuration goes into that Configuration's `"error"` entry, the array is still written and the command exits `1`.

Variables come from `buildExports:` on selected `FeatureDef`s, then `parameterBindings:` → `buildVar:` on feature parameters, then `buildOverrides:` on the Configuration (last writer wins), emitted in alphabetical order. None of the five demo models (`model_auto/`, `model_sil/`, `model/`, `model_mg/`, `model_gti/`) declares `buildExports:`/`buildVar:`, so `build-config` on them emits an empty envelope (for `c-header`, just the include guard) — correct, not an error. `examples/single-file-feature-model/` does declare them:

```
$ syscribe -m examples/single-file-feature-model/model build-config --config CONF-EX-CORTEXM-001 --format c-header --prefix APP_

/* Generated by: syscribe build-config --config CONF-EX-CORTEXM-001 --format c-header */
/* Configuration: CONF-EX-CORTEXM-001 — "CortexM + Lidar + watchdog product" */
#ifndef SYSCRIBE_CONFIG_H
#define SYSCRIBE_CONFIG_H
#define APP_ENABLE_CORTEXM 1
#define APP_PRODUCT_VARIANT "cortexm-lidar"
#define APP_WDT_TIMEOUT_MS 2000
#endif /* SYSCRIBE_CONFIG_H */
```

---

## Safety case (GSN argument tree)

`safety-case [<SG-id>] [--json]` renders the goal→argument→evidence tree for each `SafetyGoal` (or one given). It follows the GSN argument layer — `Argument` nodes (`claim`/`strategy`/`solution`, plus `context`/`justification`/`assumption`/`undeveloped` GSN nodes) that `supports:` a goal and cite `evidence:` (Requirements, TestCases, sub-Arguments, `AssumptionOfUse`) — and **always** folds in the implicit `SafetyGoal ← Requirement (derivedFromSafetyGoal) ← derivedChildren* ← TestCase (verifies)` chain (a requirement an `Argument` already cites is shown once, under the `Argument`; `--no-implicit` turns the fold-in off). Nodes with no supporting evidence are marked `[UNDEVELOPED]`, each goal carries a `[SUPPORTED]`/`[INCOMPLETE]`/`[FAILING]` verdict, and a `Completeness:` summary closes the report (also in `--json` as `completeness`, per-node `status`/`undeveloped`, per-goal `verdict`). An unknown `<SG-id>` exits 1. `--format text|json|dot|mermaid` selects the output (`dot`/`mermaid` draw the GSN diagram once per node with all its edges; `--json` is shorthand for `--format json`). TestCase leaves show their ingested verdict when a results sidecar is present.

```
$ syscribe -m model_auto/ safety-case SG-ENG-001

[SafetyGoal] SG-ENG-001 — Prevent unintended engine acceleration [INCOMPLETE]
├── [strategy] ARG-ENG-001 — Argue over independent safety monitoring and watchdog supervision
│   ├── [evidence:Requirement] REQ-ENG-SAFE-001 — Safety monitor shall detect all safety faults within 100 ms
│   │   └── [evidence:TestCase] TC-ENG-SAFE-002 — HIL — safety monitor detects all defined fault modes within 100 ms [unknown]
│   ├── [claim] ARG-ENG-003 — Software monitor and hardware watchdog fail independently [UNDEVELOPED]
│   ...

Completeness:
  goals: 1 (0 supported, 1 incomplete, 0 failing)
  requirements: 2 (0 leaf without a verifying test)
  test cases: 2 (0 pass, 0 fail, 2 unknown)
  undeveloped nodes: 1
    - ARG-ENG-003
(verdicts unknown — run `syscribe ingest-results` to populate)
```

`--json` emits `{ completeness, failureDetails, verdictsUnknown, goals: [{ id, title, verdict, status, completeness, undeveloped, arguments, requirements, assumptions }] }`. `--config <C>` projects onto a Configuration; `--no-implicit` drops the implicit requirement/test fold-in. Read-only; exit 0.

---

## Safety-readiness audit

`audit` is a read-only dashboard that aggregates existing data — it **reuses** `validate`, the `matrix` coverage computation and the [named severity profiles](#named-severity-profiles); it does not re-implement validation or coverage. It is the rollup an assessor reaches for first.

```
$ syscribe -m model/ audit
$ syscribe -m model/ audit --json              # the whole rollup as one structured document
$ syscribe -m model/ audit --profile safety    # add a named [profiles.<name>] gate to the verdict
$ syscribe -m model/ audit --config CONF-X     # variant-scoped: project onto one Configuration
$ syscribe -m model/ audit --all-configs       # gate every Configuration's variant (CI)
```

**Variant scoping (`--config` / `--all-configs`).** Certification is scoped to a *variant*. `audit --config <CONF|features>` projects the entire dashboard — verdict, W306, orphans, coverage — onto the elements **active** in that configuration (per `appliesWhen`), exactly like `validate --config`; a requirement gated out of the variant no longer trips the verdict. `audit --all-configs` audits every stored `Configuration` and exits non-zero if any fails. (The same `--config` lens is available on `metrics`, `cyber-risk`, `co-analysis`, `verification-depth`, and `safety-case`.)

The report (mirrored in `--json`) has these sections (the Verification results section appears only when test results are ingested):

1. **Requirement status split** — counts of native `Requirement`s by `status:` (`draft` / `review` / `approved` / `implemented` / `verified`), **overall** and **per top-level package** (the first `::` segment of the qualified name).
2. **SIL / ASIL distribution** — counts by `silLevel` and by `asilLevel`, plus a `QM/none` bucket for requirements that declare neither.
3. **Per-configuration coverage %** — `covered / applicable` (N/A excluded) per `Configuration` and overall, computed by the same engine as `matrix`. With no feature model, it falls back to the flat requirement→TestCase coverage.
4. **Coverage by requirement class** — the derivation-tree roll-up of `matrix --rollup`: complete / partial / none / n/a counts and percent complete per `reqClass`, honouring the `[coverage]` policy. Parents are judged by their leaves, so these figures can differ from the per-configuration grid above. In `--json` this is `coverageByClass`, or `coverageByClassError` when the `[coverage]` policy is invalid.
5. **Orphans** — counts and ids of: requirements with no active verifying `TestCase`; requirements that no element `satisfies:`; `TestCase`s whose `verifies:` is empty or resolves to nothing; and requirements with neither `derivedFrom` nor `derivedChildren`.
6. **Safety** — hazardous events; safety goals by integrity level (`ASIL x` / `SIL n` / `PL x`); goals with no derived requirement (`W805`), unreferenced hazards (`W800`), goals with no integrity level (`W801`); fault trees and events; FMEA sheets/rows with the max RPN, rows missing S/O/D (`W931`), `W903` and severity-priority (`W932`) gaps; the SPFM/LFM/PMHF hardware metrics per goal with a pass/fail/n-a result against the ASIL/SIL target; and freedom-from-interference gaps (`W034`).
7. **Security** — assets, damage and threat scenarios, cybersecurity goals by CAL, security controls, goals not implemented by a control (`W802`) or with no derived requirement (`W804`), assets in no damage scenario (`W810`), vulnerability reports (total / open), attack trees, and IEC 62443 zones (with security-level gaps) and conduits.
8. **Verification results** (only with ingested results) — present only when test results are ingested: active tests by verdict (pass / fail / unknown), safety goals by safety-case verdict (supported / incomplete / **failing**) and test plans by verdict. Under `--plan`, goals and plans are model-level and reported as `null`.
9. **Readiness verdict** — a single **PASS/FAIL** line that names *why* it failed.

### Verdict policy and exit code

| Exit code | Meaning |
|---|---|
| `0` | **PASS** — no `Error`-severity findings, no finding selected by the `[audit]` policy (default: `W306`, `W312`, and `W033`/`W805` on an ASIL C/D goal), no safety goal `failing` on ingested results, and (under `--profile`) nothing the profile promotes. |
| `2` | **FAIL** — at least one `Error` finding, **or** at least one finding selected by the `[audit]` policy (default: `W306`, the unsatisfied-safety-mechanism gate; `W033`, a hardware safety metric below its target, and `W805`, a goal no requirement derives from, when the goal is ASIL C or D), **or** a safety goal is `failing` on ingested test results (not evaluated under `--plan`), **or** at least one finding promoted by `--profile <name>`. The default policy also selects `W312`, an approved/implemented requirement whose active verifier failed. |
| `1` | The `--profile <name>` is undefined (or no `.syscribe.toml` exists). |

The default policy always fails on errors, on `W306`, and on `W033`/`W805` for ASIL C/D goals (a model with an ASIL D goal whose metrics miss target or that no requirement derives from is not "ready"; this was a PASS before GH #216). **Configurable policy:** an `[audit]` table in `<model_root>/.syscribe.toml` replaces the defaults:

```toml
[audit]
fail_on = ["W306", "W800"]      # codes that fail the verdict at any integrity level (default ["W306", "W312"])

[audit.fail_on_asil]            # code -> ASIL levels at which it fails (default W033/W805 at C and D)
W033 = ["B", "C", "D"]
W805 = ["D"]
```

A present key replaces its default wholesale, so an empty `[audit.fail_on_asil]` table opts out of the ASIL-gated defaults and relaxes the audit to the previous behaviour. Error-severity findings always fail. A malformed entry is ignored and reported as `W934`. Passing `--profile <name>` loads `[profiles.<name>]` from `<model_root>/.syscribe.toml` and additionally fails the audit if any finding that profile promotes is present, using the same promotion semantics as `validate --profile`. The JSON document has the shape `{ statusSplit, integrityDistribution, coverage, coverageByClass, coverageByClassError, orphans, safety, security, verification, verdict: { pass, reasons } }` (`verification` is `null` without ingested results).

---

## TestPlans (`testplan`)

A `TestPlan` (`type: TestPlan`, stable `TP-*` id) is a curated, per-product verification artifact: it binds a set of TestCases (the **effective set** = explicit `testCases:` ∪ `selection:` matches) to zero or more `Configuration`s at one `scope`, and is optionally offered as evidence for the goals it `demonstrates:`. The read-only `testplan` command surfaces plans, their resolved membership, their coverage and a rolled-up verdict — it **reuses** the `matrix` coverage computation and the executed-results verdict fold, not a second engine.

```
$ syscribe -m model/ testplan                                 # list every TestPlan
$ syscribe -m model/ testplan --json
$ syscribe -m model/ testplan TP-TRS-MCP-001     # detail for one plan
$ syscribe -m model/ testplan TP-TRS-MCP-001 --json
```

- **List** — one row per plan: id, title, scope, bound configurations, effective-TestCase count, coverage %, and verdict.
- **Detail (`testplan TP-X`)** — the resolved member TestCases (each flagged `escaping` when active in **none** of the plan's configs), the **in-scope requirements**, a per-config coverage grid, and the roll-up verdict. An unknown id (or an id that is not a `TestPlan`) exits `1`.

**In-scope requirements.** With `demonstrates:` set, the scope is the **goal-closure**: each demonstrated `Requirement` plus the transitive closure of its `derivedChildren`, and for a demonstrated `SafetyGoal`/`CybersecurityGoal`, the requirements that `derivedFromSafetyGoal:`/`derivedFromCybersecurityGoal:` it (and their closure). Without `demonstrates:`, the scope is the union of the `verifies:` targets of the effective TestCase set.

**Verdict** ∈ `pass | fail | incomplete | empty`: `empty` when the effective set is empty; `fail` when any member's ingested verdict is `Fail`; `pass` when every member passes; otherwise `incomplete` (no/partial results). Load results with `ingest-results`.

A plan with `configurations:` is judged on the results of those Configurations only (`ingest-results --config`), each on its own, and takes the worst of them; a result recorded for a Configuration the plan does not list never changes it. With several Configurations the detail lists the verdict of each, and a gap names its Configuration (`… in CONF-X`). A plan without `configurations:` is judged on the worst over everything recorded.

### `--plan TP-X` lens

`matrix`, `verification-depth`, `audit` and `coverage tree` accept a `--plan TP-X` lens, symmetric to `--config`. On `matrix`/`verification-depth` it restricts the requirement rows to the plan's in-scope requirements and the TestCase universe to the plan's members. On `audit` it scopes the readiness verdict: validation runs over the **full** model (so no reference escaping the plan subset is mistaken for a defect) and only findings on the plan's in-scope elements count toward the verdict. It **composes** with `--config`, is dormant-safe, and exits `1` on an unknown plan id.

```
$ syscribe -m model/ matrix --plan TP-TRS-MCP-001
$ syscribe -m model/ audit --plan TP-TRS-MCP-001 --config CONF-UAV-DELIVERY-001
$ syscribe -m model/ verification-depth --plan TP-TRS-MCP-001 --sil 4
```

---

## Traceability

### Full trace for a requirement

`trace` shows a requirement's parents, breakdown ADR, safety goal, satisfying architecture elements, and covering test cases in one view.

```
$ syscribe -m model_auto/ trace REQ-ENG-SAFE-001

# Trace: REQ-ENG-SAFE-001

**Title:** Safety monitor shall detect all safety faults within 100 ms  
**Type:** Requirement (leaf)  
**Status:** approved · domain: software · SIL: — · ASIL: D

## Parents (`derivedFrom`)

| ID | Title | Status |
|---|---|---|
| REQ-ENG-SAFE-000 | Engine ECU shall prevent safety hazards identified in HARA | approved |

## Breakdown ADR

- **ADR-ENG-SAFE-001** — ASIL D decomposition for engine safety requirement into SW + HW sub-requirements (`accepted`)

## Safety Goal (`derivedFromSafetyGoal`)

- **SG-ENG-001** — Prevent unintended engine acceleration (`D`)

## Satisfied by

| Qualified Name | Type | Domain |
|---|---|---|
| System::Software::SafetyMonitor | PartDef | software |

## Verified by

| TC ID | Name | Level | Gherkin Scenarios |
|---|---|---|---|
| TC-ENG-SAFE-002 | HIL — safety monitor detects all defined fault modes within 100 ms | L5 | 1 |

## Refined by

_(none)_
```

When a satisfying element is modelled by behavioural elements (state machines, action flows, plants — their `models:` link), a **Behavioural models of the satisfiers** section (`Satisfier | Modelled by`) appears between *Satisfied by* and *Verified by*; `model_auto/` has none, `model_gti/` does (`trace REQ-GTI-HW-001`). A **Custom links** section lists user-defined `links:` entries.

When a results sidecar (`<model_root>/.syscribe/results.json`) is present, the **Verified by** listing annotates each TestCase with its ingested verdict — `[pass]`, `[fail]`, or `[unknown]` — aggregated over its `testFunctions[].function` (same rule as the [coverage matrix](#coverage-matrix)). Pass `--linked-only` to suppress the annotations; with no sidecar the listing is unchanged.

```
$ syscribe -m model/ trace REQ-ENG-SAFE-001 --linked-only   # ignore ingested results
```

### Traceability export (`trace-export`)

`trace-export` writes **one JSON document** covering every requirement in the model — native `Requirement` and SysML `RequirementDef`/`Requirement` — with its full trace, for coverage checks in CI and for external tools (`ADR-SYS-TREX-001`, `REQ-TRS-TREX-000..004`). Where `trace` answers for one requirement and `export` dumps every element, this is the whole trace graph in one schema, computed from the same reverse indices `validate` maintains. Read-only.

```
syscribe -m model/ trace-export > trace.json
syscribe -m model/ trace-export --sort asc --out build/trace.json
syscribe -m model/ trace-export --config CONF-UAV-SURVEY-001
```

The document is `{ "version": 1, "modelRoot", "config", "sort", "requirements": [...], "summary" }`; field order is fixed and the output is byte-identical across runs, so two exports diff cleanly.

| Entry field | Content |
|---|---|
| `qname`, `id`, `name`, `type` | full qualified name, stable id (or null), label, `Requirement` or `RequirementDef` |
| `status`, `reqClass`, `reqDomain`, `file` | lifecycle status, class, domain, model-root-relative path |
| `derivedFrom`, `derivedChildren` | `[{qname, id}]` — parents (authored) and children (reverse index) |
| `breakdownAdr` | `{qname, id, status}` or null |
| `satisfiedBy` | `[{qname, id, type, domain}]` — every satisfying element |
| `verifiedBy` | `[{qname, id, testLevel, status, verdict}]` — `verdict` is `pass`/`fail`/`unknown` from the results sidecar, or null without one |
| `refinedBy` | `[{qname, id}]` — use cases / behaviours that `refines:` it |
| `coverage` | `{leaf, satisfied, verified, integrationVerified}` |

`coverage` applies exactly the rules `W300`, `W002` and `W305` enforce: a leaf (no `derivedChildren`) is `satisfied` when at least one element satisfies it, `verified` when at least one `active` TestCase verifies it, and `integrationVerified` when an `active` L3/L4/L5 TestCase does; a `retired` TestCase is listed but never counts. `summary` gives the counts of requirements, leaves, satisfied, verified and integration-verified. A user-defined link type that `extends` a built-in link with `coverage = true` contributes to the same lists. Every reference is a full qualified name plus `id`; a reference that does not resolve is kept as `{ "qname": "<as written>", "unresolved": true }`, never dropped.

- **`--config <C>`** projects the model onto a configuration exactly as `export --config` does (a stored `Configuration` id/qname or an ad-hoc `Features::A,Features::B` set): requirements, satisfiers, verifiers, parents and children inactive in `C` are omitted from every list, `coverage` is computed over the projected lists, and `config` records `{ "id", "qname", "name", "activeFeatures": [...] }` (`id`/`qname` null for an ad-hoc set). An unresolvable configuration is a usage error (stderr names it, nothing on stdout, exit 1). Without it `config` is `null`.
- **`--sort directory|asc|desc`** orders the requirement list *and every nested list*: `directory` (the default) is the walker's file order (the order `export` and `ls` use), `asc`/`desc` by full qualified name; the choice is recorded in `sort`. An unknown value is a usage error naming the three.
- **`--out <file>`** writes the document (creating parent directories) instead of printing it.

The MCP server exposes the same document as the read-only `trace_export {config?, sort?}` tool. See `syscribe help trace-export`.

### What does this component satisfy?

```
$ syscribe -m model_auto/ why System::Software::SafetyMonitor

# Why: System::Software::SafetyMonitor

**Type:** PartDef · **Domain:** software

## Satisfied requirements

| ID | Title | Status | reqDomain | SIL | ASIL |
|---|---|---|---|---|---|
| REQ-ENG-SAFE-001 | Safety monitor shall detect all safety faults within 100 ms | approved | software | — | D |
| REQ-ENG-SAFE-004 | Rev limiter shall cut fuel and retard ignition above 6500 rpm within 20 ms | approved | software | — | A |
| REQ-ENG-SAFE-005 | Throttle close command shall be verified by position feedback within 200 ms | approved | software | — | A |

## Verification coverage (via satisfied requirements)

| TC ID | Name | Level | Covers |
|---|---|---|---|
| TC-ENG-SAFE-002 | HIL — safety monitor detects all defined fault modes within 100 ms | L5 | REQ-ENG-SAFE-001 |
| TC-ENG-SAFE-005 | HIL — rev limiter enforces fuel cut and ignition retard independently of TPS | L5 | REQ-ENG-SAFE-004 |
| TC-ENG-SAFE-006 | HIL — stuck-open throttle detected by position feedback verification | L5 | REQ-ENG-SAFE-005 |
```

### Which test cases cover a requirement?

```
$ syscribe -m model_auto/ who-verifies REQ-ENG-SAFE-001

# Verification: REQ-ENG-SAFE-001

**Title:** Safety monitor shall detect all safety faults within 100 ms

| TC ID | Name | Level | Gherkin Scenarios | Status |
|---|---|---|---|---|
| TC-ENG-SAFE-002 | HIL — safety monitor detects all defined fault modes within 100 ms | L5 | 1 | active |
```

### Verification-depth & independence report

`verification-depth` gives the fleet-wide view that `trace` shows one requirement at a time: for each requirement, the **distinct** `testLevel`s among its active verifying TestCases, a count, and a depth flag — `none` (no active test), `hil-only` (only L5), `single` (one level), or `ok` (≥2 levels). With test results ingested, a failing test and an automated test whose functions did not run do not count as a level (so a requirement whose only tests fail is `none`) and are listed in `Failing` / `Not run` columns. Diversity/independence of verification is a core SIL-4 expectation.

```
$ syscribe -m model_sil/ verification-depth --sil 4

# Verification depth (9 requirements)

Counts `active` TestCases only (draft, approved and retired ones do not count).

| Requirement | SIL/ASIL | Levels | Count | Flag | Failing | Not run |
|---|---|---|---|---|---|---|
| REQ-SIL-SAFE-001 | 4 | L4 | 1 | single | — | — |
| REQ-SIL-SAFE-002 | 4 | L5 | 1 | hil-only | — | — |
| REQ-SIL-SW-002 | 4 | L2 | 1 | single | — | — |
...
```

- **`--sil <v>` / `--status <s>`** filter the rows (same `--sil` semantics as `list`).
- **`--json`** emits an array of `{id, silLevel, asilLevel, levels, count, failing, notRun, flag}`.
- **`--min-levels N`** turns it into a CI gate — exits non-zero when any reported requirement has fewer than `N` distinct verification levels. Combined with `--sil 4`, gates only that tier:

```
$ syscribe -m model/ verification-depth --sil 4 --min-levels 2   # fail the build if a SIL-4 req is verified at <2 levels
```

### All relationships on an element

`links` shows every outbound and inbound relationship — useful for impact analysis before editing a file.

```
$ syscribe -m model_auto/ links System::Software::SafetyMonitor

# Links: System::Software::SafetyMonitor

**Type:** PartDef | **File:** model_auto/System/Software/SafetyMonitor.md

## Outbound relationships

| Relationship | Target | Target Type |
|---|---|---|
| satisfies | REQ-ENG-SAFE-001 | Requirement |
| satisfies | REQ-ENG-SAFE-004 | Requirement |
| satisfies | REQ-ENG-SAFE-005 | Requirement |

## Inbound relationships

| Source | Relationship | Source Type |
|---|---|---|
| Diagrams::SafetyRequirements | shapes.ref | Diagram |
| Diagrams::SensorReadingSeq | shapes.ref | Diagram |
| Diagrams::SystemOverview | shapes.ref | Diagram |
| Safety::FMEA::FMEA-ENG-001::FM-ENG-006 | subject | FMEAEntry |
| Safety::FMEA::FMEA-ENG-001::FM-ENG-010 | subject | FMEAEntry |
| Vehicle::PowertrainECU::softwareImage::safetyMonitor | typedBy | Part |
```

### What references this element?

```
$ syscribe -m model_auto/ refs System::Software::SafetyMonitor

# References to: System::Software::SafetyMonitor

| Source | Relationship | Type |
|---|---|---|
| Diagrams::SafetyRequirements | shapes.ref | Diagram |
| Diagrams::SensorReadingSeq | shapes.ref | Diagram |
| Diagrams::SystemOverview | shapes.ref | Diagram |
| Safety::FMEA::FMEA-ENG-001::FM-ENG-006 | subject | FMEAEntry |
| Safety::FMEA::FMEA-ENG-001::FM-ENG-010 | subject | FMEAEntry |
| Vehicle::PowertrainECU::softwareImage::safetyMonitor | typedBy | Part |

6 reference(s)
```

When the argument is **not** an element qualified name but a raw reference target — such as an `implementedBy:` source path — `refs` reverse-maps it back to the declaring element(s). A directory prefix matches every file beneath it:

```
$ syscribe -m model/ refs src/scheduler/

# References to: src/scheduler/

| Source | Relationship | Type |
|---|---|---|
| System::Software::Scheduler | implementedBy | PartDef |
```

**Item and question citations.** `refs REQ-X#grant-keys` (an item anchor written `{#grant-keys}` after the item's number in REQ-X's body), `refs REQ-X#5` (an item by position) and `refs PI-Y#Q3` (a PlanningItem question) list the elements whose body cites that item or question, with the citation as written and its line; an anchor and a number naming the same item match each other. `refs REQ-X` adds an *Item and question citations* section. `impact REQ-X#grant-keys` starts the traversal from that one item: the citing elements (`via cited by`) and everything downstream of them. See [item anchors](../model-guide/requirements.md#item-anchors-and-references).

**Attribute values** (GH #452). `refs <Elem>.<attr>` (an element id, qualified name or unique basic name — an unresolved or ambiguous one exits 1 — then one of its attributes: a `features:` entry with a value, an Attribute child, a tagged value `Stereotype.key`, or a budget field such as `ram`) prints the attribute's current value and unit and three sections: *Uses* — every value reference `{{Elem.attr}}` to it; *Literal copies of the current value* — numeric literals equal to it in the bodies of elements that link to `Elem` (the `W095` rule); *Stale copies of previous values* — literals equal to a value the attribute held in an earlier commit of its file (the `W096` rule; at most `[agents] audit_limit` commits, nothing without git). `--json` prints one object `{attribute, element, path, value, unit, file, uses, copies, stale}`. `show`, `export-html` and the web detail panel render each `{{Elem.attr}}` as the value and its unit. See [value references](../model-guide/value-references.md).

### Follow one link type (`follow`)

`follow` walks a single named link from an element — a project-defined link type declared in `[linkTypes]` (see [User-Defined Link Types](../model-guide/link-types.md)), its declared `inverse`, or a built-in link (`satisfies`, `verifies`, `derivedFrom`, `refines`, `supertype`, `typedBy`, `allocatedTo`, `models`, `subsets`) or reverse index (`satisfiedBy`, `verifiedBy`, `derivedChildren`, `refinedBy`, `specializedBy`, `allocatedFrom`, `modeledBy`, `subsettedBy`, `typedUsages`).

```
$ syscribe -m model/ follow <elem> <link> [--reverse] [--transitive] [--depth N] [--format text|json|dot]
```

- **`<elem>`** — stable id or qualified name.
- **`--reverse`** — walk against the link (`follow X mitigates --reverse` ≡ `follow X mitigatedBy`).
- **`--transitive`** — follow to a fixed point; cycles terminate. **`--depth N`** bounds the hops and implies `--transitive`. Default: one hop.
- **`--format`** — `text` (default; one row per reached element: depth, id/qname, type, name), `json` (`{start, link, direction, results: [{qname, id, type, name, depth, from}]}`), or `dot` (Graphviz digraph).

An unknown element or link name exits non-zero; an unknown link name prints the available names.

```
$ syscribe -m examples/link-types/model/ follow Architecture::WatchdogMonitor mitigates
$ syscribe -m examples/link-types/model/ follow REQ-BRK-003 mitigatedBy --format json
$ syscribe -m examples/link-types/model/ follow REQ-BRK-001 derivedChildren --depth 3 --format dot | dot -Tsvg > tree.svg
```

### Inspect SysMLv2 submodels (`sysml`)

```
$ syscribe -m model/ sysml [--json]
```

Read-only. For every package declaring `sysmlSubmodel: true` ([Native SysMLv2 Submodels](../model-guide/sysmlv2-submodel.md)) it lists the `.sysml`/`.kerml` files parsed (and whether each parsed), the number of ingested elements per element kind, the parsed-but-unmapped construct counts per kind (the data behind `W543`, including unresolved package-level `satisfy`/`include`), a `Parser:` line naming the `sysml-v2-parser` release and the `W540`-`W543` findings raised for the submodel. `--json` emits `{"parser": {name, version, astVersion}, "submodels": [{package, indexFile, fileCount, filesParsed, files, elementTotal, elementsByKind, unmappedTotal, unmapped, findings}]}`. With no submodel it says so and exits zero (MCP equivalent: the read-only `sysml_submodels` tool, same JSON).

### Report memory budgets (`budgets`)

```
$ syscribe -m model/ budgets [--json]
```

For every hardware part that declares a capacity (`ramCapacity`, `flashCapacity`, `nvmCapacity`), shows each resource: used, capacity, margin, limit, utilisation and the largest contributors — the software allocated to the part and everything it contains, each counted once, RAM including `stack`. `validate` fails with `E690` when use is above `capacity × margin / 100` (the part's own `margin`, else `[budgets] margin` in `.syscribe.toml`, else 100) and with `E691` for a malformed size or margin (REQ-TRS-BUD-001..003). With nothing declared it says so and exits 0.

A margin `Requirement` names the rows that check it in `budgetChecks:` (`{element, resource: ram|flash|nvm|cpu, maxUtilisation?}`); with `verificationMethod: analysis` and every check passing it is verified by the roll-up — no `W002`/`W003`, and `requirement-coverage` grades it `budget-pass` — while a failing check is `W694` and a malformed one `E694`. `--json` lists under each row's `checkedBy` the requirements that check it (REQ-TRS-BUD-007, GH #565).

### Lay out a software part's detailed design (`design-report`)

```
$ syscribe -m model/ design-report <part> [--json]
```

The detailed-design work product (ASPICE SWE.3) of one software `PartDef`/`Part`: its level and description, interface (its own operations and those of the ports it contains), behaviour (the `ActionDef`s realising its operations), data (features with type, unit and range), resources (`ram`, `flash`, `nvm`, `stack`, `period`, `deadline`, `wcet`, `priority`), code (`implementedBy:`), the requirements it satisfies, and the tests that verify it with their verdicts. An empty section says `None.`; an element that is not a software part is a usage error (exit 1). See [Software design levels](../format/spec.md).

### Report stereotype applications (`meta`)

```
$ syscribe -m model/ meta [--def <Def>] [--group-by <key>] [--json]
```

Without `--def`, counts the applications of every stereotype. With `--def <Def>` it lists the elements that apply `Def` or a specialisation of it; `--group-by <key>` groups them by that tagged value (written or defaulted), largest group first, an element without the value in `(unset)`. `syscribe -m model/ meta --def Regulatory --group-by status` is the compliance worklist (REQ-TRS-META-052). Gate the same data in CI with `validate --deny-meta Regulatory.status=unverified` or a standing `[gates] deny_meta` list in `.syscribe.toml`, which `baseline create` also honours (REQ-TRS-META-051, -054). A coverage threshold per stereotype is `[[gates.coverage]]` with `select = "Safety where integrity >= 2"` and `min_complete` (a percentage, default 100): `validate` lists the selected requirements — drafts and not-applicable ones excluded — that are not `complete` in the `matrix --rollup` sense and exits 2 when fewer than that percentage are (REQ-TRS-META-053).

### List the project's link types (`link-types`)

```
$ syscribe -m model/ link-types [--json]
```

Lists every valid `[linkTypes.<name>]` declaration in `.syscribe.toml` — description, inverse, `extends` base and relaxed codes, coverage, source → target types, cardinality, `acyclic`, `suspect` — with the number of instances in the model. Entries rejected with `W630` are not listed as usable. With none declared it says so, shows how to declare one, and exits zero. This is the command an LLM authoring agent should run before writing any `links:` entry (MCP equivalent: the read-only `link_types` tool; `follow` is also exposed over MCP).

### What a Configuration leaves open (`residual`)

```
$ syscribe -m model/ residual --config <Configuration> [--json]
$ syscribe -m model/ configure <Configuration> --stage <stage> [--json]
```

`residual` lists every feature and parameter with a binding window that the Configuration's effective selection and bindings do not decide, grouped by the stage each can next be bound at and by that stage's `binder`; items no later stage can bind (a window that closed before or closes exactly at the Configuration's stage, or an item decided before `runtime`) are listed apart as closed, exactly the items the resolved variability contract calls closed, and each applicable `parameterConstraints:` entry is shown as `satisfied`, `violated` or `undetermined` on the partial binding (MCP equivalent: the read-only `residual` tool). For a staged Configuration it also lists the constraints the open choices can break — feature rules found by the SAT solver and `parameterConstraints:` entries by range reasoning, each with one example combination or as `unknown` — which the running system has to enforce (`REQ-TRS-BT-041`; `--json`: `breakable[]`). `[variability] residual_constraints = true` in `.syscribe.toml` makes `validate` warn `W756` for a staged, non-draft Configuration that has one. `configure --stage` restricts the forced/free report to features whose window contains the stage. See `ADR-SYS-BT-001` and spec §9.8.

### Which feature interactions no product contains (`sample`)

```
$ syscribe -m model/ sample [--t 1|2|3] [--seed N] [--base <Configuration>] [--max-configs N]
                            [--write <dir>] [--id-prefix CONF-<AREA>] [--no-slices] [--json]
```

`sample` reports how many valid t-tuples of feature decisions (default `t = 2`: every pair of features, each selected or not, that some valid product contains) the authored Configurations cover, lists the uncovered ones, and proposes valid Configurations that cover the rest, one product at a time (IncLing/YASA style, on the same SAT encoding as `feature-check --deep`). The universe is the concrete features that vary between valid products, without `retired` ones. Output is deterministic for a seed (default 0). Each proposal binds the required parameters that have no default, satisfying `parameterConstraints:`, and reports `newSlices`, the TestCases whose verification slice it changes (`--no-slices` skips it). `--base <CONF>` samples only what an approved staged or consolidating Configuration leaves open and proposes children `derivedFrom:` it; a model with cross-tier `requires:`/`excludes:` needs it. `--write <dir>` (inside the model) writes the proposals as draft `CONF-SAMPLE-*` Configurations tagged `sampled` through the guarded write, and writes nothing (exit 1) if any proposal was dropped or would add an error. `t` above 3 or more than 10 000 000 candidate tuples is refused. `[variability] interaction_coverage = <t>` in `.syscribe.toml` makes `validate` warn `W255` while the non-draft Configurations leave valid t-tuples uncovered. See `syscribe help sample`, spec §9.11.1 and `ADR-SYS-SAMPLE-001`.

### The coverage grid at a binding stage (`matrix --stage`)

```
$ syscribe -m model/ matrix --stage <stage> [--json]
```

Shows the Requirement × Configuration grid as it can be known at that stage: a requirement (or covering test) that depends on a feature whose window extends beyond the stage and that no Configuration in the column's chain has decided by then is `?` — neither covered nor a gap, and not counted as applicable. `validate --config` on a staged Configuration lists the elements its projection retains (`I750`) and the ones that rely on a retained element being absent (`W752`); `residual` lists the same set. See spec §9.8, `ADR-SYS-BT-001`.

### The late-bound parameter file (`params`)

```
$ syscribe -m model/ params export --config <Configuration> [--stage <stage>] [--out FILE] [--schema FILE] [--allow-open]
$ syscribe -m model/ params check <FILE> --config <Configuration> [--stage <stage>] [--deny <CODES>] [--json]
```

`params export` generates a deterministic YAML values file — feature toggles and the parameters whose binding window contains the stage, keyed by stable `FEAT-*` id — from a Configuration, so a system that binds parameters at `load` or `runtime` has a file to read; `--schema` also writes its JSON Schema. It fails, naming each, when a required parameter has no value, default or fallback; `--allow-open` writes marked placeholders. `params check` validates a values file against the same contract (`E760`–`E762`, `E204`–`E206`) and reports a file generated from a different model state as `W751`. It also judges the file as a product with what the Configuration has closed (`REQ-TRS-BT-040`): a broken feature rule is `E763`, a broken `parameterConstraints:` entry `E764` (`W755` for `severity: warning`); an entry that reads a value the file does not set is listed as undetermined (`--json`: `undetermined[]`). See spec §9.8, `ADR-SYS-BT-001`.

### List the binding-time stages (`binding-times`)

```
$ syscribe -m model/ binding-times [--json]
```

Lists the effective binding-time vocabulary, earliest first: the built-in `compile < load < runtime`, refined by `[bindingTimes.<name>]` tables in `.syscribe.toml` (`description`, `binder`, `after`, `before`). A `bindingTime:` that names none of these is `E230`; a malformed entry is `W750` and is ignored whole. Run it before authoring a `bindingTime:` (MCP equivalent: the read-only `binding_times` tool; `--agent-instructions -m <root>` also appends a "Project binding times" section when the vocabulary is refined). See `ADR-SYS-BT-001`.

Custom links also appear in `links` (outbound under the type name, inbound under its `inverse`), `refs`, `trace`, `show`, and `impact` (whose `--kinds` accepts custom type names).

---

## Suspect links (`suspect`)

```bash
syscribe -m <root> suspect list
syscribe -m <root> suspect accept <source> <target>
syscribe -m <root> suspect accept --all
syscribe -m <root> suspect accept --all-unbaselined
```

A **suspect link** is a trace link whose target changed after the link was last reviewed. Review stores a baseline — a BLAKE3 hash of the target's normative projection (body + normative frontmatter; editorial fields such as `name` and `extRef` excluded) — on the *source* element, in `traceBaselines:` (an element with no `.md` of its own — a `foreignFormat:` plugin's, an `annotationFormat:` package's or a `sysmlSubmodel: true` package's — keeps its baselines on that package's `_index.md`, in `elementBaselines:` keyed by its qualified name; an entry for a name no longer produced is `W097`). `validate` recomputes it and reports a mismatch as **`W090`** (gate CI with `validate --deny W090`). Detection is opt-in: an unbaselined link is never flagged by `validate`, only listed by `suspect list`, which reports every suspect and every unbaselined link. `suspect accept <source> <target>` re-baselines one reviewed link; `--all` re-baselines every currently-suspect link; `--all-unbaselined` is the one-time onboarding switch that baselines every link with no baseline yet and never overwrites an existing one. User-defined `links:` take part unless their link type sets `suspect = false`. A citation of an anchored requirement item in a source's body (`REQ-X#grant-keys`) is an item-level link (kind `cites`) whose baseline hashes that item only, so editing or inserting another item never makes it suspect: `suspect accept <source> REQ-X#grant-keys`. A by-number citation (`REQ-X#5`) cannot be baselined and is refused with a hint to add an anchor. MCP: `suspect_list` and the guarded `suspect_accept`. See [suspect links](../design/suspect-links.md).

```bash
syscribe -m model/ suspect list
syscribe -m model/ suspect accept TC-UAV-CARGO-001 REQ-UAV-CARGO-001
```

## Link provenance and review (`link-review`)

```bash
syscribe -m <root> link-review list [--all] [--state <s>] [--method <m>] [--json]
syscribe -m <root> link-review record <source> <target> [--method <m>] [--note <text>] [--by <who>]
syscribe -m <root> link-review accept <source> <target> --by <name> --as-human
syscribe -m <root> link-review export [--all] [--kind <k>] [--out <file>]
syscribe -m <root> link-review ingest <verdicts.json>
```

An element can record how each of its trace links was asserted, and who reviewed it, in `linkProvenance:` (`ADR-SYS-LINKPROV-001`). `list` shows the links needing attention: those an external check rejected, and those an agent asserted or a script inferred that nobody has reviewed. `record` writes how a link was asserted; `accept` records a person's review and baselines the target; `export` and `ingest` exchange candidate links and verdicts with an external validator. With `[traceability] require_reviewed_links = true`, a link needing review gives no coverage credit. For an element with no file of its own (a plugin's, an annotated-source marker, a SysML v2 submodel element, a `featureTree:` entry) these commands read and write its anchor's `elementLinkProvenance:` under its qualified name (GH #575). See [Who asserted this link?](../model-guide/traceability.md#who-asserted-this-link-and-did-anyone-review-it).

## Overlays of imported requirements (`overlay`)

```bash
syscribe -m <root> overlay list [--json]
syscribe -m <root> overlay accept <id|qname> | --all [--dry-run]
syscribe -m <root> overlay show <id|qname>
```

An element of an `importedFrom:` package is a read-only base file; its local fields live in a `type: Overlay` file that records `baseHash:` (ADR-SYS-OVERLAY-001). `overlay list` shows every overlay with its target, path and state (`current`, `stale`, `unbaselined`, or `dangling`/`invalid`/`duplicate` for one that is not merged). After reviewing a stale overlay (`W570`), `overlay accept` records the base's current hash; `--all` accepts every stale or unbaselined overlay. `overlay show` prints the overlay's fields and local notes and, with git, a diff of the base text since `baseHash` was recorded. MCP: the read-only `overlay_list`. See `syscribe help overlay`.

## Release baselines (`baseline`)

```bash
syscribe -m <root> baseline create --tag <tag> [--name <n>] [--approver <a>] [--frozen-scope <sel>] [--id <BL-id>] [--allow-dirty] [--require-reviewed] [--no-transferred]
syscribe -m <root> baseline verify <BL-id> | --all [--detail]
syscribe -m <root> baseline diff <BL-A> <BL-B> [--detail]
syscribe -m <root> baseline diff <BL> --current [--detail]
syscribe -m <root> baseline list
syscribe -m <root> baseline show <BL-id>
```

A `Baseline` (`BL-*`) freezes a scope of the model into a git-anchored, content-hashed snapshot — the artifact an assessor points at. `create` hashes every in-scope element, seals the aggregate, records the current `HEAD` (a clean work tree is required unless `--allow-dirty`), and writes the `Baseline` element (`model/Baselines/<id>.md`) plus a JSON manifest (`<git-root>/baselines/<id>.manifest.json`); both locations are configurable under `[baselines]` in `.syscribe.toml`. `--frozen-scope` takes `;`-separated clauses (`package=`, `types=`, `status=`, `tags=`, `config=` for a projected variant, `closureFrom=` for a trace closure); omitted, the whole model is frozen. `validate` re-checks every seal: drift is `E520` on a `released` baseline, `W520` on `approved`, silent on `draft`; seal/manifest tamper is `E521`, an unresolved `supersedes:` `E522`. `verify` recomputes seals and checks the git tag, `diff` reports element-level adds/removes/changes (`--detail` reconstructs field changes via `git show`). MCP exposes `baseline_list`/`baseline_verify`/`baseline_diff` read-only; sealing stays a CLI/CI action. See `syscribe help baseline`.

```bash
syscribe -m model/ baseline list
syscribe -m model/ baseline verify --all
```

---

## Authoring helpers

### Resolve a cross-reference

Verify that a qualified name or stable ID is resolvable before writing it into a `derivedFrom:` or `satisfies:` field.

```
$ syscribe -m model_auto/ check-ref System::Software::ThrottleControl

resolved  System::Software::ThrottleControl
type      PartDef
file      model_auto/System/Software/ThrottleControl.md
```

`check-ref` also resolves an item or question citation before you write it in prose — `REQ-X#grant-keys`, `REQ-X#5`, `"REQ-X item 5"` or `PI-Y#Q3` — printing the item's number, anchor and first line, or the question's status, text and answer. A citation that does not resolve exits `1` with the reason (the same condition `validate` reports as `W092`).

### Find the file path for an element

```
$ syscribe -m model_auto/ path-for REQ-ENG-SAFE-001

model_auto/Requirements/Safety/REQ-ENG-SAFE-001.md
```

### Get the next available ID

`next-id` scans the model for all IDs matching a prefix and returns the next unused one — prevents ID collisions when adding new elements.

```
$ syscribe -m model_auto/ next-id REQ-ENG-SAFE

REQ-ENG-SAFE-006
```

A plain `next-id` records nothing, so two scripts or agents that ask before either has written its element get the same id. When ids may be allocated concurrently, reserve them (GH #432): `--reserve [--count N] [--by <who>]` allocates the next `N` ids, prints them one per line and records each with its owner and an RFC 3339 time, so every later `next-id` skips them. Concurrent `--reserve` runs never return the same id: the store is read, changed and replaced (temporary file + rename) under an exclusive lock.

```
$ syscribe -m model_auto/ next-id REQ-ENG-SAFE --reserve --count 2 --by agent-3

REQ-ENG-SAFE-006
REQ-ENG-SAFE-007
```

The store is `<git common dir>/syscribe/reserved-ids.json` — shared by every worktree of the clone and never committed — or, outside git, `<model>/.syscribe/reserved-ids.json`; reservations are kept per model root (keyed by its path in the repository). A reservation ends when an element with that id exists (dropped on the next `next-id` run), with `next-id --release <id>`, or after `[ids] reservation_ttl` (default `24h`; `30m`, `7d`, `90s`; a malformed value is `W046`). `next-id --list-reserved [--json]` lists the live ones; `validate` reports one that expired with no element as the informational `I012`. The MCP `next_id` tool takes `reserve`, `count` and `by`.

### Print a frontmatter template

`template` prints a ready-to-fill skeleton for any element type — every type in the inventory, including `Baseline` and the less common SysML types (`OccurrenceDef`, `ConcernDef`, `Succession`, …); only `FMEAEntry` is excluded, since its rows are authored inside `template FMEASheet`. Skeletons follow the current schema (`StateDef` uses the canonical `source`/`target`/`accept` transition keys with an `isInitial` state) and are checked in CI to validate cleanly apart from their placeholder references. An unknown type exits 1 and lists every known type. Pipe a skeleton directly into a new file.

```
$ syscribe -m model_auto/ template Requirement

---
type: Requirement
id: REQ-PREFIX-001
name: "The system shall ..."
status: draft
requirementKind: system
reqDomain: system
verificationMethod: test
# silLevel: 1
# asilLevel: A
# dalLevel: B
# derivedFrom:
#   - REQ-PARENT-001
# breakdownAdr: ADR-XXX-001
# decompositionKind: independent   # ASIL D / SIL 4 decomposition: independent | redundant | diverse
# derivedFromSafetyGoal: SG-PREFIX-001
# derivedFromCybersecurityGoal: CSG-PREFIX-001
---

The system shall ...

## Rationale

Why this requirement exists.

Why this requirement exists.
```

Create a new requirement file in one step:

```bash
syscribe -m model_auto/ template Requirement \
  > model_auto/Requirements/Safety/REQ-ENG-SAFE-006.md
```

### Scaffold Gherkin scenarios

`scaffold-gherkin <TC>` generates (or aligns) the `## Scenario` Gherkin blocks in a `TestCase` body from its `testFunctions:`, so each declared function has a matching scenario stub.

```bash
syscribe -m model/ scaffold-gherkin TC-ENG-SAFE-002          # print the aligned body to stdout
syscribe -m model/ scaffold-gherkin TC-ENG-SAFE-002 --fix    # write the changes back to the file
```

Without `--fix` it is a read-only preview; with `--fix` it rewrites the file in place (frontmatter preserved). The argument resolves by qualified name or stable `TC-*` id.

### Move / rename an element

`move <source> <dest>` relocates an element or package to a new qualified name and **rewrites every cross-reference** that pointed at it.

```bash
syscribe -m model/ move System::Software::FuelControl System::Software::FuelGovernor
syscribe -m model/ move System::Software::FuelControl System::Software::FuelGovernor --dry-run
```

The source resolves by qualified name or stable id; both positionals are required. `--dry-run` reports the file move plus every reference rewrite without touching disk.

### Safe field mutation (`set`)

`set <qname|id> <op>` mutates one field on an existing element — a narrow, schema-aware
alternative to hand-editing YAML frontmatter, so an agent-authored typo (`status: verifed`, a
dangling `achieves.add` target) is caught immediately, not only at the next full-model
`validate`. Forms:

```bash
syscribe -m model/ set REQ-UAV-NAV-001 status=approved
syscribe -m model/ set TC-UAV-NAV-001 status=active --dry-run
syscribe -m model/ set PI-HPLE-001 status=done            # W310 check if achieves: isn't verified yet
syscribe -m model/ set PI-HPLE-001 achieves.add REQ-TRS-HPLE-001
syscribe -m model/ set PI-HPLE-001 evidence.add ref=TC-UAV-NAV-001
syscribe -m model/ set PI-HPLE-001 evidence.add path=src/nav/controller.rs [rationale=<text>]   # rationale= makes it a waiver: no proof of done (GH #593)
syscribe -m model/ set REQ-UAV-NAV-001 reqDomain=software    # <scalar>=<value>
syscribe -m model/ set REQ-UAV-NAV-001 tags.add smoke        # <list>.add <value>
syscribe -m model/ set TP-UAV-001 configurations.add CONF-UAV-DELIVERY-001 --by agent-x --commit
syscribe -m model/ set TP-UAV-001 testCases.remove TC-UAV-NAV-007   # <list>.remove <value>
syscribe -m model/ set ADR-SYS-BASELINE-001 amendment.add kind=clarification reason="Name the manifest directory" --by alice
```

**Amendments** (GH #454). `amendment.add kind=clarification|scope-change reason=<text> [ref=<ref>] [by=<who>] [date=<YYYY-MM-DD>]` appends `{date, by, reason, ref?, kind}` to the `amendments:` list of an `ADR` or `Requirement` — the record of a change made after acceptance. `date` defaults to today (UTC) and `by` to `--by`; `ref=` must resolve (a question `PI-X#Qn`, an element id such as a `ReviewRecord`, or a commit), else the edit is refused (the `E330` bar). A `scope-change` without an owner reference (an answered question, a ReviewRecord, a person's commit) is written with a `W325` note. `show` prints the history as an `## Amendments` table and `export-html` renders it on the element page. With `[traceability] require_amendments = true` in `.syscribe.toml`, `validate` raises `W324` for an accepted ADR or confirmed Requirement whose body or normative fields changed since the commit that set its status (uncommitted edits included) with no amendment dated on or after the change; it reads at most `[agents] audit_limit` (default 200) commits per file and reports nothing without git.

**Generic fields.** `<scalar>=<value>` sets one of `name` (an id-identified element's label; a name that is an identity segment is a rename, use `move`), `assignedTo`, `responsibility`, `breakdownAdr`, `asilLevel`, `reqDomain`, `reqClass`, `requirementKind`, `verificationMethod`, `testLevel`, `itemType` (replaced in place, or appended when absent). `<list>.add <value>` appends to one of `tags`, `blockedBy`, `derivedFrom`, `verifies`, `satisfies`, `confirms`, `hazardousEvents`, and a TestPlan's `configurations`, `testCases` and `runsOn` (`runsOn` also on a TestCase) (an item already present is a no-op); `<list>.remove <value>` takes an entry out (an emptied list becomes `[]`). For `configurations`, `testCases` and `runsOn`, `.add` refuses a value that is not a Configuration, TestCase or TestEnvironment, and a field the element's type does not have (GH #537). The edit is first applied to a candidate copy of the model and validated; if it would introduce a new error on the edited file (e.g. `E302` for an out-of-enum `reqDomain`, `E720` for a dangling `blockedBy`) it is refused and nothing is written. New warnings are printed as notes. Any other field is refused with the list of supported ones.

`status=<value>` is checked against the target type's own enum when it has one
(`Requirement`/`TestCase`/`TestPlan`/`ADR`/`PlanningItem`/`ReviewRecord`) — an invalid value is
refused with the allowed list, no file written — and is a true single-line splice (byte-identical
elsewhere), not a full YAML round-trip. `achieves.add`/`evidence.add` append to their list
without disturbing existing order, each validated before anything is written (`achieves.add`
must resolve to a native Requirement; `evidence.add ref=` must resolve to some element,
`path=` must resolve as `validate` resolves it: `repo:<path>` repository-relative, `model:<path>` or a bare path model-relative, an `http(s)://` URI or package reference external). Both are line-level edits too: only the
new item's lines are inserted, so YAML comments and every other line survive untouched.
Adding an entry that is already there (the same `achieves:` id, or an `evidence:` entry with
the same `ref:`/`path:`) is a reported no-op. `--dry-run` previews the unified diff without
writing.

### Claim markers for concurrent multi-agent work (`claim` / `release`)

Running several agents against one model, `claim`/`release` give an orchestrating process a
place to answer "is anyone already on this?" instead of reconstructing it from `git status` or
its own memory of what it dispatched:

```bash
syscribe -m model/ claim PI-HPLE-001 --by agent-session-01VRUS
syscribe -m model/ release PI-HPLE-001
```

`claim` sets `claimedBy:`/`claimedAt:` on a `PlanningItem`, refusing when the item is already
`status: done` (nothing to claim) or already claimed by a *different* `--by` value (re-claiming
with the same value is allowed and refreshes `claimedAt:`). `release` clears both fields
regardless of `status:`. Both resolve by qualified name or stable id, refuse on a
non-`PlanningItem` target, and support `--dry-run`. `claimedBy` shows up in `show <PI-id>` and
`list PlanningItem --json`. Two simultaneously-active (`in_progress` or claimed) PlanningItems
that overlap by `achieves:` or `evidence[].path` raise `W311` on the next `validate`.

**Leases** (GH #485, `ADR-SYS-HARNESS-001`). A claim lasts `[agents] claim_ttl` (default `24h`;
`30m`, `8h`, `7d`, … as `[ids] reservation_ttl`) from `claimedAt`, so an agent that stops
mid-task does not block the item for ever. An expired claim no longer holds the item: `next`
offers it (with `expiredClaim: {by, at}` and a hazard), `W311` no longer counts it as active,
and another agent's `claim` takes it over — refreshing both fields and printing
`took over <PI>'s expired claim by <who> (claimed <when>)`. A live claim is still refused, with
the time it expires. `release` and a re-claim by the same claimant are unchanged (re-claim to
keep a long task); there is no new field. `show` marks an expired `claimedAt`, and
`list PlanningItem --json` carries `claimExpired`. A claim whose `claimedAt` is missing or does
not parse never expires. A malformed `claim_ttl` is `W762`, and the default applies.

---

## Format spec browser

The `spec` subcommand gives you the full Syscribe format specification without leaving the terminal. No model root needed.

```bash
syscribe spec                  # table of contents
syscribe spec types            # all element types and their schemas
syscribe spec fields           # complete frontmatter field reference
syscribe spec validation       # every validation rule code, one row each
syscribe spec traceability     # traceability rules R-001–R-007
syscribe spec safety           # safety/security analysis elements
syscribe spec behaviour        # state machines, action flows, plants, models:, composites
syscribe spec evidence         # simulate, @verifies, requirement-coverage, exec-coverage
syscribe spec diagrams         # diagram elements, derived views, styles, context diagrams
syscribe spec variability      # feature models, configurations, {{Features::…param}} placeholders
syscribe spec export           # schema of export and export --resolved
```

---

## LLM authoring prompt

Print the prompt that instructs an LLM to produce valid Syscribe models:

```bash
syscribe --agent-instructions
```

Pipe it directly into your LLM tool of choice:

```bash
syscribe --agent-instructions | llm "Create a brake-by-wire model for ISO 26262 ASIL D"
```

---

## Use by agents and MCP servers

The CLI is designed to be driven by an agent (Claude Code, a CI script, or an MCP server tool) without any modification. Every command writes structured output to stdout and exits cleanly.

### Setting the model root from the environment

Agents that launch subprocesses should set `SYSCRIBE_MODEL` once rather than repeating the flag on every command:

```bash
export SYSCRIBE_MODEL=model_auto/
syscribe validate --json   # no -m needed
syscribe show System::Software::SafetyMonitor
syscribe next-id REQ-ENG-SAFE
```

### Machine-readable validation output

`validate --json` emits a JSON array, one object per finding. An agent reads this directly without parsing Markdown tables.

```json
[
  {
    "code": "W803",
    "severity": "warning",
    "file": "model_auto/Security/VR-ENG-002.md",
    "message": "VulnerabilityReport has status: open — ensure it is being tracked and mitigated"
  }
]
```

An empty array means the model is valid. The exit code follows the [CI gating contract](#ci-severity-gating): `0` when there are no `Error` findings and no gate tripped — so a model with only warnings still exits `0` unless a gating flag (`--deny`, `--max-warnings`, `--warnings-as-errors`, `--profile`) is set — `1` when any `Error` finding is present or on a usage error, and `2` when warnings tripped a gate.

### The incremental authoring loop

The recommended workflow for an agent authoring a new model is to write files in batches and validate after each one. The validator output tells the agent exactly what to fix before moving on.

```
agent writes Batch 4 — Requirements
  → syscribe -m model_auto/ validate --json
  → reads [{"code":"E310","file":"...","message":"missing breakdownAdr"}]
  → fixes the file in the same turn
  → syscribe -m model_auto/ validate --json
  → reads []   ← clean; move to Batch 5
```

See the [LLM Workflow guide](../model-guide/llm-workflow.md) for the full eight-batch sequence and per-batch error checklist.

### Commands useful to agents

| Command | What it returns | When to use |
|---|---|---|
| `validate --json` | JSON findings array | After every batch of writes |
| `validate --file <path>` | Scoped findings | After editing a single file |
| `check-ref <qname\|id>` | Resolved type and file, or error | Before writing a cross-reference |
| `next-id <prefix>` | Next unused stable ID | Before writing a new REQ-*, TC-*, ADR-* |
| `next-id <prefix> --reserve --by <you>` | Reserved ids, skipped by every other caller | When other agents may allocate ids at the same time |
| `show <qname>` | Full element fields and doc | To read an element before modifying it |
| `trace <req-id>` | Parents, ADR, safety goal, satisfiers, test cases | Impact analysis before changing a requirement |
| `owners <path>` | Design elements whose `implementedBy:` names the code, the requirements they satisfy, the tests that verify them | Before changing code, and to pick the tests to run after |
| `guard <path>` | Whether `[agents] protected_paths` lets an agent write the file | Before a file edit that bypasses syscribe's writers; as a `PreToolUse` hook (`--hook claude-code`) |
| `links <qname>` | All outbound and inbound relationships | Impact analysis before changing an element |
| `path-for <qname\|id>` | File path (the `-m` root as given + the element's path) | To open or overwrite the file for an element |
| `list <type> [scope]` | All elements of a type, optionally scoped | To enumerate IDs in use before authoring |
| `features` | The feature model as a tree (groupKind, constraints, params, config rollup) | To survey a product line's variation points |
| `feature <qname>` | One feature's card: constraints, params, configs, gated elements | To see what a feature means and gates |
| `matrix --features` | Feature × Configuration grid | To see which feature ships in which product |
| `list <type> --feature <F>` | Elements gated by feature `F` (via `appliesWhen:`) | To find what a feature controls |
| `why-active <el> --config <C>` | Whether an element is active in a product, and why | To debug a projection |
| `--agent-instructions [topic]` | Full generation prompt; `magicgrid` topic = a dedicated MagicGrid modeling prompt | System prompt for a model-authoring session |

### The built-in MCP server (`syscribe mcp`)

syscribe ships a first-class **Model Context Protocol server** over stdio — no shell-wrapping required. An MCP client (Claude Code/Desktop, an editor, an agent runtime) spawns it as a subprocess:

```bash
syscribe -m model/ mcp              # full read + guarded-write surface
syscribe -m model/ mcp --read-only  # read/query only (write tools hidden)
syscribe -m model/ mcp --no-watch   # do not auto-reload on file changes
syscribe -m model/ mcp --tools standard   # advertise only the core + planning tools (35)
```

Register it with Claude Code:

```bash
claude mcp add syscribe -- /abs/path/to/syscribe -m /abs/path/to/model mcp
```

**Tool profiles (GH #621, ADR-SYS-MCP-003).** The server has 86 tools. `--tools <spec>`, or `[mcp] tools = "<spec>"` in `.syscribe.toml` (the flag wins), limits what `tools/list` advertises: `<spec>` is a comma-separated list of the profiles `all` (default), `core` (26 tools plus `tool_help` and `reload`) and `standard` (`core` + `planning`, 35 tools), the groups `core`, `planning`, `evidence`, `variability`, `diagrams`, `overview` and `admin`, and single tool names (`--tools core,variability,trace_export`). **Use `--tools standard` for Cursor** (which sends at most 40 tools to the agent and drops the rest) **and for any client that loads every tool definition upfront** (GitHub Copilot CLI on a model without tool search, VS Code with many servers): `standard` is about 19 KB of definitions, `all` about 47 KB. Claude Code defers MCP definitions and loads one when a task needs it, so `all` costs it little. `tool_help` and `reload` are always advertised and `--read-only` still removes the write tools. A call to a tool outside the profile is refused with a tool error that names its group and the `--tools`/`[mcp] tools` value that enables it; `tool_help` (no argument) lists every tool with its group and whether it is advertised, and `tool_help {tool}` returns one tool's full help and input schema. An unknown name in `--tools` ends start-up with exit code 1; in `[mcp] tools` it is reported on stderr and every tool is advertised. The groups are listed in `syscribe help mcp`.

```bash
claude mcp add syscribe -- /abs/path/to/syscribe -m /abs/path/to/model mcp --tools standard
```

Each tool description is at most 300 characters and each parameter description at most 100; every input schema is sent compacted (no `$schema`, no `"null"` type members, no width-only number `format`, no boolean schemas). A test keeps the whole `all` list within 48,000 bytes and `core` within 17,000 bytes.

Clients that probe before the handshake work too: a request sent before `initialize` (GitHub Copilot CLI opens with `server/discover`) is answered with JSON-RPC error `-32601` (method not found), notifications are ignored, and the server keeps waiting for `initialize`; after it, an unknown method also gets `-32601` and the session continues (GH #615).

It exposes structured read tools and a small set of guarded-write tools; references are accepted as id / qualified-name / display-name, and write tools are `dry_run`-by-default, return every new/resolved finding (errors carry a `gating` flag), and refuse commits that leave a dangling reference, a reference to the wrong kind of element (`E104`, `E105`, `E235`, `E311`, `E711`, `E715`), an unwaived evidence `ref` that resolves to nothing (`E716`) or a link-type error. Run **`syscribe help mcp`** for the full, current tool list (kept in sync with the server by a test). By category:

| Category | Tools |
|---|---|
| Navigate / query | `get_element`, `search`, `list_by_type`, `tree`, `neighbors`, `graph_query`, `trace`, `impact`, `owners`, `link_types`, `follow`, `server_stats`, `sysml_submodels`, `export_sysml`, `validate`, `validate_element`, `reload` |
| Large-model overview & search | `stats`, `digest`, `search_text`, `summarize`, `topics`, `clusters` |
| Suspect links & baselines | `suspect_list`, `link_review_list`, `baseline_list`, `baseline_verify`, `baseline_diff` |
| Authoring helpers | `describe_type`, `template`, `explain_finding`, `check_ref`, `next_id`, `coverage` |
| Variability | `features`, `feature_check`, `configure`, `project`, `diff_configs`, `why_active` |
| Evidence & coverage | `coverage_matrix`, `coverage_gaps`, `evidence`, `requirement_coverage`, `exec_coverage`, `trace_export` |
| Diagram / doc integrity | `lint_docs`, `render_diagram`, `diagram_coverage`, `generate_view` |
| Report passthrough | `run_report` (allowlisted, read-only reports) |
| Tool help | `tool_help` (every tool, its group and full help; advertised under every profile) |
| Guarded writes | `create_element`, `update_element`, `move_element`, `delete_element`, `edit_feature`, `apply_changes`, `ingest_results`, `suspect_accept` |

`update_element` (and the `update` operation of `apply_changes`, and the web server's `PUT /api/elements/<qname>`) rewrites only the top-level frontmatter keys it is given: a changed key's whole block is replaced by its new value, a `null` key's block is deleted (comment lines above it stay), and a new key is appended at the end of the frontmatter. Comments, blank lines, quoting, key order, the other keys and the body (unless `doc` is given) keep their bytes, so a client that must keep a user's formatting can use it for structural fields such as `features:`, `connections:` or `layout:`. Frontmatter that cannot be split into top-level keys safely (a flow-style or sequence document, a quoted, complex, anchored or `<<` merge key, an alias whose anchor is under another key, CRLF line endings) is re-serialised whole, as before; either way the written frontmatter parses to the same mapping.

It also serves the format spec, project config, and each element as **resources**; offers element-reference **completion**; and exposes authoring **prompts** (`create-model`, `create-magicgrid-model`, `add-requirement`, `break-down-requirement`, `add-testcase-for`, `traceability-review`) and **workflow prompts** with the exact tool sequence (`add-requirement-with-test`, `record-test-evidence`, `review-change-set`, `close-planning-item`, `check-variant`). The `initialize` instructions are generated from the model — its real id prefixes, status vocabularies and gates (`mcp --print-instructions` prints them).

The server watches the model root (including `.syscribe.toml` and `.syscribe/results.json`) and every `[repos]` peer root, and reloads its in-memory model automatically when a model input changes on disk (an editor save, a branch switch, another tool), so you rarely need the `reload` tool. Event bursts are debounced and a path/size/mtime fingerprint of the inputs (`.md`, `.sysml`, `.kerml`, `.rhai`, `.syscribe.toml`, `.sysmlignore`, `results.json`, and files under `foreignFormat:`/`annotationFormat:` packages) decides whether anything actually changed, so the server's own writes are not reloaded twice. A half-saved file whose frontmatter does not parse defers the reload (the current model is kept, a warning is logged) until the next change. Each automatic reload sends a `{"event":"reload","source":"watch"}` logging message and `resources/list_changed`. `--no-watch` turns this off; `--read-only` servers still watch.

### The built-in language server (`syscribe lsp`)

```bash
syscribe -m <root> lsp
```

`syscribe lsp` is a Language Server Protocol server over stdio (`Content-Length`-framed JSON-RPC), spawned by an editor's LSP client for the model bound at `-m`. It speaks only standard LSP methods, so any LSP-capable editor works: diagnostics (the validator's findings, on open, after each save-triggered reload and, for unsaved edits, after a short debounce), go to definition, find references, hover, workspace symbols, field-aware completion for cross-reference fields and `type:`/`status:`, stable-id rename (returned as a `WorkspaceEdit`, validated in memory first), a code lens with `verifiedBy`/`derivedChildren`/suspect-link counts, and quick fixes for `E310` (set `breakdownAdr:`) and `W090` (accept a suspect link, via the `syscribe.suspectAccept` command). It validates unsaved buffers too (GH #382). Open documents that differ from their files are laid over the saved model. After a debounce (300 ms by default), a document-local pass publishes the findings the edited text decides alone, within milliseconds. A whole-model pass follows for that document and for every open document whose findings changed. That pass is incremental (GH #429): only the edited documents are parsed again and spliced into the loaded model, and the findings, identical to a full validation of the saved edit, are computed once per overlay state; on a 10,000-element model it answers within 300 ms in a release build. Saving or closing a document makes the file win again. The initialization options `validateOnType` (default `true`) and `validateDebounceMs` turn this off or tune it; in VS Code they are the settings `syscribe.validateOnType` and `syscribe.validateDebounceMs`. The server never writes a file for this. See `syscribe help lsp`.

The `.sysml` and `.kerml` files of a `sysmlSubmodel: true` package are served too (GH #645): findings are placed on the name they report (a parse error on its line), go to definition leads from `satisfy 'REQ-…'` to the requirement and from a name to its declaration in the text, find references on a requirement lists the SysML element that satisfies it, and completion after `satisfy`/`verify` offers requirement ids in quotes. Diagnostics of such a file follow a save, and rename is not offered there. The VS Code extension (0.3.0) starts the client for these files as well as Markdown.

For a new author it also knows the format itself (GH #381). At a key position in the frontmatter, completion offers the fields valid for the element's `type:`, required ones first, each with its type, description and a snippet (`reqDomain: ${1|system,hardware,software|}`, a list or mapping scaffold for a structured field); inside an entry of `quantities:`, `transitions:`, `parameters:` and the like it offers the entry's keys. In an empty file, or one holding only `type: <Type>`, a "<Type> (skeleton)" item inserts `syscribe template <Type>` with an unused id (the file name when that is a free id, else the next free id for the directory's prefix, as `next-id` counts it) and the remaining placeholder references as tab stops. Hovering a key documents the field: type, whether this type requires it, description, values and the validation codes that govern it (`breakdownAdr` names `E310`). The values of `status`, `testLevel`, `reqDomain`, `verificationMethod`, `silLevel`, `asilLevel` and every other enumerated field complete with a one-line meaning each. All of it is read from `syscribe spec fields` (including its "Enumerated values" table), `help <Type>`, `syscribe template` and `syscribe spec validation`, so a field added to the reference is completed and documented with no further change; a unit test fails if a field row is not catalogued. Completion and key hover read the open buffer, so they work before the file is saved.

It also knows which product you are working on (GH #383). The setting `syscribe.configuration` (an initialization option, and live through `workspace/didChangeConfiguration`; in VS Code the setting of the same name) names a `Configuration`, as `validate --config` takes it; empty is the whole model. With one selected, diagnostics are the findings of `validate --config <C>`, escaping references (`W019`/`E226`) included, over the same overlay of unsaved buffers; a document whose element is not active in that configuration shows a single informational hint, "not active in CONF-X: `appliesWhen: …`", tagged `Unnecessary` so the editor greys it, instead of its findings. Hover adds whether the element is active and why (as `why-active` explains it), and the lens `active in N of M configurations` adds `· active in CONF-X` or `· not active in CONF-X`. The command `syscribe.validateAllConfigurations` (`workspace/executeCommand`) returns the rows of `validate --all-configs --json` with the worst result and the summary line. With a configuration selected, the `verifiedBy`/`derivedChildren`/suspect-link lens counts only what is active in it. A client that declares `window.workDoneProgress` gets standard `$/progress` while a switch recomputes. In VS Code, a status-bar item shows the selected configuration and picks another, and "Syscribe: Validate all configurations" shows the summary. With no configuration selected the output is exactly what it was.

Quick fixes cover the findings new authors meet most (GH #384). `W001` gets "Rephrase with shall" when the text is a single sentence. `W002`/`W305` get "Create draft TestCase": a new `status: draft` `TC-…` file with the next free id, `verifies:` set and a `scaffold-gherkin` scenario; the finding stays until the scenario is written and the test activated. `W300` gets "Add `satisfies:`" on an architecture element of a compatible domain. `W005` gets "Set derivedFrom" to a candidate parent, with its breakdown ADR. `E310` also gets "Create proposed ADR". An unresolved reference gets "Did you mean" and "Create <Type>". A malformed id gets "Change id to …", which also rewrites the references and the file name. A status outside the vocabulary gets "Set status to …". The refactor "Create child requirement" makes a new child; it is always offered and its title names the findings it raises (for example, that the parent will need an integration-level test, `W305`). Every fix is a `WorkspaceEdit`, checked in memory before it is offered: it must remove its finding and add none (`ADR-SYS-LSP-005`; the draft TestCase may leave its `W002`/`W305`). An Information-level finding (`I…`) a fix adds never counts against it, and the child refactor's title does not name one. A new file uses `CreateFile`, offered only to clients that declare resource operations. A client that resolves `edit` through `codeAction/resolve` gets the candidates at once and each is checked when picked; one that fails comes back with no edit, disabled with the reason (or explained in a warning message). Other clients get only the checked fixes. `validateOnType` and `validateDebounceMs` are read at startup only: changing them takes a server restart.

The trace can be walked with the editor's own views (GH #385). The type hierarchy (`textDocument/prepareTypeHierarchy`) is the requirement breakdown: supertypes are the parents a requirement's `derivedFrom:` names, subtypes its derived children, so expanding upwards from a leaf gives its parent chain. For definitions (`PartDef`, `PortDef`, `ItemDef`, …) it is the `supertype:` specialization: supertypes are the `supertype:` targets, subtypes the elements whose `supertype:` names it. The call hierarchy (`textDocument/prepareCallHierarchy`) is `satisfies:`/`verifies:`: the incoming calls of a requirement are its satisfiers and then its verifying tests, the outgoing calls of a test the requirements it verifies, each with the frontmatter lines that name the target. User-defined link types that `extends` these bases (with `coverage` on) count as them, labelled `via <type>`; with a configuration selected, inactive elements are left out. In VS Code these are "Show Type Hierarchy" and "Show Call Hierarchy". Stable ids and qualified names that resolve become links (`textDocument/documentLink`) in the body and in free-text fields such as `name:` and `reason:`, and an item citation such as `REQ-X#latency` links to the cited item's line; code fences other than Gherkin ones are skipped. The outline (`textDocument/documentSymbol`) lists the element, its fields, the headings and, for a TestCase, its Gherkin scenarios in order, and for a `StateDef` its states with their transitions; the frontmatter and fenced blocks fold. Workspace symbols carry the package as `containerName`, a kind per element type and, for an id-identified element, the id in the name. The hierarchies read the saved model, as definition and references do; links, the outline and folding read the editor's text.

Diagnostics explain themselves (GH #386). Each carries `codeDescription.href`, the code's own row of the [rule reference](../validation/rules.md) on the published site, through its stable anchor (`#e101`); the initialization option `docsBaseUrl` (in VS Code the setting `syscribe.docsBaseUrl`) points it at a self-hosted copy or at a local `mkdocs build` as a `file://` URL, and `""` turns the link off. Hovering inside a diagnostic's range adds, per code, the text of `syscribe explain <code>` (what the rule checks and its usual fix), the link and the quick fixes `codeAction` offers for that code. A finding that involves another element carries `relatedInformation` pointing at that element's `id:` line (or `name:` line): the other holder of a duplicate id (`E101`) or qualified name (`E108`), the parents of a derived requirement without `breakdownAdr:` (`E310`), the still-proposed ADR (`W303`), the satisfiers of a parent requirement (`E312`), the inactive target of an escaping reference (`E226`/`W019`). `I` codes are information; a deprecated-key finding (`W075`) is tagged `Deprecated` on the key. Hovering a requirement shows the first lines of its text, `reqDomain`/`reqClass`, its parents, derived children and satisfiers, and its verification state in the words of `coverage tree` (`verified`, `planned`, `uncovered`; a parent's roll-up with its leaves) with each verifying test's last recorded verdict; with a configuration selected, of its projection.

### Wrapping CLI commands instead

If you prefer not to run the built-in server, any MCP host that can execute shell commands can wrap individual `syscribe` commands as tools (one tool per command, `SYSCRIBE_MODEL` set once). Each handler runs the command, captures stdout, and returns it; the agent calls `syscribe validate --json` after every write and proceeds only on `[]`.


## `changes` — what changed between two revisions

```bash
syscribe -m model/ changes <revA> [<revB>] [--types T1,T2] [--package <qname>] [--json]
```

Element-level diff of the model between two git revisions (`<revB>` defaults to the working tree), with no sealed baseline needed. Elements are paired by stable `id:` (else qualified name): each entry is `added`, `removed`, `moved` or `modified`, and a modified one names the `status` transition, links added/removed, `evidence:` added/removed, other changed fields and whether the body changed. Reformatting YAML or re-wrapping whitespace produces no entry. References that stopped (or started) resolving are listed after the entries. Exit `0` whether or not anything changed; `1` for an unknown revision, a non-git directory, or a model directory absent at a revision.

## `impact --files` and `check-staged` — review and commit time

```bash
syscribe -m model/ impact --files src/sched.c                  # what does this file touch?
syscribe -m model/ impact --since main --fail-on-unreviewed    # CI: the model must move with the code
syscribe -m model/ check-staged [--fix-hints] [--json]         # pre-commit: only what is staged
syscribe -m model/ check-staged --install-hook                 # pre-commit and commit-msg hooks
syscribe -m model/ check-staged --commit-msg .git/COMMIT_EDITMSG   # what the commit-msg hook runs
```

**`impact --files` / `--since <rev>`** starts from changed files instead of one element. Each path is mapped to the elements bound to it — an element's own file, `implementedBy:` (a file or a directory), a `TestCase`'s `sourceFile:` and a `PlanningItem`'s `evidence[].path`, resolved like `W023` — and the traversal runs from that set (default both directions, depth 2: unit → requirement → verifying tests). Output groups the affected elements by type and marks each `changed` or `not changed`; files that map to nothing are listed separately. `--fail-on-unreviewed` exits `2` when an affected requirement or test was not itself changed. The MCP `impact` tool takes `files` and `since` the same way.

**`check-staged`** validates only what the commit touches: the staged model files plus the elements that directly reference them, checked on the unprojected model and under each `Configuration` a touched element is active in (`--skip-configs` omits those), reporting only findings on touched elements. It judges the staged content — the working tree when it matches the index, otherwise an export of the index — and, for a staged deletion or rename, also everything the commit newly breaks compared with `HEAD`. A commit that stages no model file exits `0` without loading the model. Exit `1` on an error, `2` on a warning gated by `--deny`/`--max-warnings`/`--warnings-as-errors`. `--fix-hints` explains each code and names the commands that fix it; `--install-hook` writes a `pre-commit` hook and a `commit-msg` hook (honouring `core.hooksPath`), refusing to overwrite either one it did not write (it prints the line to add instead, still installs the other and exits `1`), and each hook lets a commit through, with a message, if `syscribe` is not on `PATH`. Staged paths that `[agents] protected_paths` covers are named (`protectedPaths` in `--json`) without failing this check.

**`--commit-msg <file>`** (GH #485, `REQ-TRS-HARNESS-005`) is the commit-time backstop for `protected_paths`, run by the `commit-msg` hook with the message file, where git knows both the message and the author. It refuses the commit (exit `1`) when the commit is an agent's — a `Syscribe-Actor` trailer, or an author name (`GIT_AUTHOR_NAME`, else `git var GIT_AUTHOR_IDENT`) matching `[agents] actors`, unless the message says `Syscribe-As: human`: the `W760` audit's rule, shared code — and a staged path anywhere in the repository (added, changed or deleted) is protected in either spelling, the evidence sidecar exempt as the audit exempts it. The refusal names each path, its rule and glob, and how a person commits it; a person's commit is never refused, and nothing is refused without `[agents]`. Comment lines and the diff below git's scissors line are ignored. `--json` gives `{schemaVersion, configured, agent, refused: [{path, rule, pattern, sidecar}], ok}`. It catches a change made through a shell and by a harness with no hooks; a commit made with `--no-verify` is still reported by `validate` as `W760`.

## Finding your way: `help`, `explain`, `template`

Discovery works without a model directory.

```bash
syscribe help                        # every command, grouped
syscribe help PlanningItem           # a type: fields, enums, skeleton, validation codes, commands that act on it
syscribe help --search evidence      # rank commands, options, types and spec sections by keyword (-k works too)
syscribe help tasks                  # common jobs → the command for each
syscribe explain E106                # what a finding means and the commands it points to (help E106 is the same)
syscribe template Requirement        # a skeleton; no model needed (a configured id prefix is used when a model is present)
```

`help <Type>` accepts any element type, case-insensitively. Its command list is derived from the man pages (every page that names the type, plus the commands that act on any element), so it follows the commands rather than a hand-kept table. `describe_type` over MCP returns the same `commands` and `codes`.

**Typos.** A mistyped command lists the three nearest with their one-line purpose; an unknown option, `set` field, `set status=` value or `template` type is answered with `Did you mean '…'?`. Only the message changes — exit codes are unchanged.


## `agent-guide` — an instruction block for agents, generated from the model

```bash
syscribe -m model/ agent-guide                          # print the block
syscribe -m model/ agent-guide --write CLAUDE.md        # update only the marked region of CLAUDE.md
syscribe -m model/ agent-guide --check CLAUDE.md        # CI: exit 1 if the region is out of date
syscribe -m model/ agent-guide --format json --sections types
syscribe -m model/ agent-guide --harness claude-code --write    # CLAUDE.md + merged .claude/settings.json
syscribe -m model/ agent-guide --harness cursor --check         # .cursor/rules/syscribe.mdc is current
```

Projects that let scripts or LLM agents edit the model usually hand-write the same guidance (id prefixes, what each status means, which command does which job, which gates must pass), and it goes stale. `agent-guide` builds it from the loaded model and `.syscribe.toml`: the **ids** in use and their `next-id` command (with any `[ids.prefixes]` extras), per lifecycle **type** its status vocabulary, required fields and working commands, the exact **gates** to run (`validate`, plus `validate --profile <name>` per profile, and the `[gates]` they enforce) and the safe-mutation **rules** (`next-id`/`template`, `set`/`move`/`claim`/`release` instead of hand edits, `--dry-run` previews). `--sections ids,types,gates,rules` selects a subset.

The output is deterministic — no timestamps, no tool version — so it changes only when the model or its configuration does. The Markdown is wrapped in `<!-- syscribe:agent-guide -->` … `<!-- /syscribe:agent-guide -->`. `--write` replaces only that region (creating the file, or appending the region to a file that has none) and never touches text outside it; repeated or unbalanced markers are refused and the file left as it was. `--check` exits `1` when the region is missing or differs from what would be generated. The MCP server's `initialize` instructions come from the same data.

**Per-harness configuration** (GH #485, `REQ-TRS-HARNESS-006`). `--harness claude-code|agents-md|cursor` (repeatable) generates what each harness reads, in the project directory (the repository root, else the working directory holding the model): `claude-code` the `CLAUDE.md` region and `.claude/settings.json` (a `PreToolUse` hook, matcher `Edit|Write|NotebookEdit`, running `syscribe -m "$CLAUDE_PROJECT_DIR/model/" guard --hook claude-code`, and a `SessionStart` hook running `agent-guide --harness claude-code --check`); `agents-md` the `AGENTS.md` region; `cursor` `.cursor/rules/syscribe.mdc` (`description`, `alwaysApply: true`, then the region). Alone it prints them; `--write` writes all or none (each cleared by the agent `protected_paths` guard first; `--dry-run` writes nothing); `--check` exits `1` naming each missing or stale file. `settings.json` is merged — only syscribe's hooks, recognised by their command, are added or replaced, every other setting, hook and the key order are kept, and a file that does not parse or is misshapen is refused unchanged. `--write <file>`/`--check <file>` handle a `settings.json` and an `.mdc` by kind, so CI gates each generated file with one line. The full walk-through is [Agent harnesses](../model-guide/agent-harnesses.md).


## `schema` and `capabilities` — the front-end contract

```bash
syscribe schema [<name>]
syscribe capabilities [--json]
```

See the paragraph near the top of this page; `syscribe help schema` and `syscribe help capabilities` have the details.

## `timing` — where the time goes

```bash
syscribe -m model/ timing [--json]
```

See the paragraph near the top of this page and [incremental validation](../design/incremental-validation.md).

## `new` — scaffolding

```bash
syscribe -m model/ new feature Gimbal --under Features [--group alternative] [--mandatory]
syscribe -m model/ new configuration CONF-X-001 --from CONF-BASE --stage runtime
syscribe -m model/ new parameter Features::Gimbal gain --range 0..10 --default 5 --stage load --latest runtime
```

See the paragraph near the top of this page; `syscribe help new` has the details.

## `health` — the status-bar summary

```bash
syscribe -m model/ health [--json]
```

See the paragraph near the top of this page; `syscribe help health` has the details.

## `bind` and `timeline` — staged binding

```bash
syscribe -m model/ bind CONF-X Features::Motor.kv 1100 [--dry-run] [--json]
syscribe -m model/ timeline CONF-X [--json]
```

See the paragraph near the top of this page; `syscribe help bind` and `syscribe help timeline` have the details.

## `change-impact` — what an edit would affect

```bash
syscribe -m model/ change-impact <element> --set requires='[Features::B]' [--json]
syscribe -m model/ change-impact FEAT-X --param motorKV --param-set range="900..1000"
```

See the paragraph near the top of this page; `syscribe help change-impact` has the options.

## `children` — explorer tree data

```bash
syscribe -m model/ children [<node>] [--view configurations] [--offset N] [--limit N] [--json]
```

See the paragraph near the top of this page; `syscribe help children` has the details.

## `explain-feature` — why a feature is in its state

```bash
syscribe -m model/ explain-feature <feature> [--from CONF] [--select FEAT-X=true]... [--json]
```

See the paragraph near the top of this page; `syscribe help explain-feature` has the options.

## `propagate` — what a partial selection forces

```bash
syscribe -m model/ propagate [--from CONF] [--select FEAT-X=true]... [--stage S] [--json]
```

See the paragraph near the top of this page; `syscribe help propagate` has the options.

## `context` — a bounded briefing on one element

```bash
syscribe -m model/ context REQ-X-001 [--depth N] [--max-bytes N] [--format text|markdown|json]
```

See the paragraph near the top of this page for what the bundle holds; `syscribe help context` has the options and the order in which a too-large bundle is cut down.

For a `PlanningItem` (GH #485, `REQ-TRS-HARNESS-007`) the bundle also carries what an agent needs before starting it: `requirements` (each `achieves:` requirement's full text, its `breakdownAdr` and its `derivedFrom` ancestors, nearest first), `ancestors` (their text, when it fits), `design` (the elements that `satisfies:` those requirements, with their `implementedBy:` paths) and `hazards` (the claim lease — `live`, `expired` or `undated` with `expiresAt` — the `implementedBy:` paths `[agents] protected_paths` keeps an agent from editing, and suspect links touching the item, the requirements or the design). Each of these sections has its own share of `--max-bytes` (requirements 30 %, ancestors 8 %, design 12 %, hazards 10 %); a requirement text cut to fit is marked `textTruncated` and counted in the truncation notice (`requirementTextsCut`). Since GH #643 (`REQ-TRS-HARNESS-008`) it also says why those requirements exist, in `why` (*Why* in text, after the requirements; left out when there is nothing to say): each safety goal (`derivedFromSafetyGoal`) and cybersecurity goal (`derivedFromCybersecurityGoal`) of an achieved requirement or of one of its `derivedFrom` ancestors, with its text, integrity level, `safeState` and `ftti`, the achieved requirements it explains (`of`) and the ancestor that names it (`via`); after each goal its `hazardousEvents:` or `threatScenarios:`, one line each (rating, situation, first line of the text); and last the text under the *Decision* heading of each `breakdownAdr` (the whole body when it has no such heading). `why` has a 15 % share: a decision's text gives way first (cut, `textTruncated`, counted in `whyTextsCut`), then items go from the end, decisions first. The JSON only gains properties, so `schemaVersion` stays `1.0`; the MCP `context` tool returns the same.

## `questions` and `steps` — a PlanningItem's decisions and breakdown

```bash
syscribe -m model/ questions --open                      # every open question, with its owning item
syscribe -m model/ questions --item PI-RTH-001 --json
syscribe -m model/ set PI-RTH-001 question.add text="Which UART?" recommended=UART2
syscribe -m model/ set PI-RTH-001 question.answer Q1 text=UART2 by=alice
syscribe -m model/ set PI-RTH-001 question.defer Q2
syscribe -m model/ steps PI-RTH-001 [--open] [--depth N] [--json]
syscribe -m model/ list PlanningItem --open-questions
```

**Questions** are the decisions a `PlanningItem` is waiting on, kept inline in its `questions:` list (`{id, text, recommended?, status, answer?, answeredBy?, answeredAt?, answerBy?}`, `status` `open | answered | deferred`; `answerBy: human` reserves the answer to a person — see the agent policy below). They are detected from that field, never inferred from prose; each is private to its item and addressed `PI-X#Q1`. `questions` lists them across the model (`--open`, `--status`, `--item`, `--json`); `show` prints an item's; `list PlanningItem --open-questions` keeps items with an open one. `validate` checks them (`E724`–`E727`) and warns (`W317`) when an item is `done` with an open one — answer it, or `question.defer` it to say the gap is deliberate. An open question does not make an item `blocked`. `set … question.*` edits only the affected entry and leaves comments and order alone; `--dry-run` previews. An unknown `Qn`, an empty text or a non-PlanningItem exits 1 and writes nothing.

**Steps** are child items, not a new field: `steps <PI>` renders the children recursively with status, `assignedTo`, `claimedBy`, blockers, open questions and — for a done leaf — whether it has evidence, under a roll-up (`3 of 7 leaves done · 1 blocked · 3 todo`). `--open` hides finished subtrees, `--depth N` limits depth. The parent's status is not derived from its children; a disagreement (all leaves done but the item not, or the item done with unfinished leaves) appears under *Notes (not findings)* and `validate` stays silent. Over MCP: read tools `questions` and `steps`, and the guarded `question` write tool.

## `next` and `done` — what to work on, and whether to stop

```bash
syscribe -m model/ next [--limit N] [--json]    # exit 2 when nothing is offered
syscribe -m model/ done <PI-id> [--json]        # exit 2 when something is missing
```

The two calls any agent harness (Claude Code, Codex, an editor agent) needs around its own loop, so none of them re-derives the answers from the model (GH #485). Both only read.

`next` offers the `todo` or `in_progress`, unclaimed, leaf `PlanningItem`s whose `blockedBy:` is all met and that have no open question reserved to a person. The most pressing item comes first (GH #622): candidates are ordered by effective priority (`urgent`, `high`, `medium`, `low`), then work that was started and left (`in_progress`, unclaimed), then by id. An item's own priority is its optional `priority:` (absent = `medium`, another value `E729`; `set <PI> priority=high`); its effective priority is the highest own priority of the item and of the open work that waits on it — through `blockedBy:`, a composite on its open steps, and an unmet non-PlanningItem blocker (an undecided ADR) on the item that `achieves:` it — computed, never written, and reported as `priority`/`effectivePriority`/`raisedBy`/`raisedVia` in `next --json`. `list PlanningItem --priority urgent,high` filters on the own priority (`medium` also matches an absent one); `steps`, `show` and `context` show both. Priority never changes which items are offered. Each candidate lists its hazards (an open question an agent may answer, overlap with active work by a shared `achieves:`, as `W311`), and every item not offered is listed with its reason: claimed by whom, blocked by what, waiting on a person, composite (work its steps), or a status such as `blocked`. To take the item run `claim <PI> --by <agent>`; for its briefing `context <PI>`. `in_progress` items that nobody is working on may be stale; check their last change before resuming one.

`done <PI>` judges the model as it would be with the item `done` and prints each check: `steps` (a composite's children are done), `questions` (none open), `blockers` (all met), `evidence` (`E719`, and `W310` for the requirements it achieves), `validate` (no errors), `gates` (no `[gates]` stereotype condition or coverage threshold tripped), `trace-code` (clean, when a `[traceCode]` table exists) and `status` (whether this invocation may set `done`: when `[agents] human_only_status` reserves it for a person and the invocation is an agent's, the result is a *handoff*: everything holds, but a person sets the status). The `--json` form is `{ready, needsPerson, missing, checks: [{check, result, detail}]}`. The MCP tools `next_item` and `done_check` return the same data, and the `close-planning-item` prompt starts from `done_check`.

## `due` — recurring checks and expiry dates

```bash
syscribe -m model/ due [--as-of YYYY-MM-DD|today] [--within P30D] [--type T]... [--config C] [--overdue] [--json | --format ics]
syscribe -m model/ set <PI-id> completion.add [date=…] [outcome=done|skipped|failed] [note=…] [evidence.path=…] --by <you>
syscribe -m model/ validate --as-of YYYY-MM-DD    # adds W780–W783, I780, I781, W943
```

`due` lists every element with `recurs:` (TestCase, PlanningItem, ReviewRecord, a `[types]` type with `recurs = true`) and every expiry date (a declared date field with `expires = true`, `TestEnvironment.calibrationDue`, `ResidualRisk.expires`) with its last done date and source, next due date, state (`overdue`, `due`, `soon`, `ok`, `never`, `failing`, `expired`, `expiring`, `ended`) and days left, sorted by due date (GH #638, `ADR-SYS-RECUR-001`, spec §12.15). `--overdue` exits 2 when a non-draft item is overdue, never done or expired; `--format ics` writes an iCalendar to-do list with RRULEs. Plain `validate` reads no clock; the agenda codes need `--as-of`. A recurring PlanningItem logs occurrences with `completion.add` — `status: done` ends the recurrence — and `next --as-of` offers it only while it is due. `baseline show <BL> --due` evaluates the agenda as of the baseline's date; `export-html --as-of` adds an Agenda report; the web UI has an Agenda page (`/due`). Guide: [Recurring checks](../model-guide/recurrence.md).

## The planning gates: `[planning]`

An opt-in `[planning]` table in `<model_root>/.syscribe.toml` tightens how PlanningItems and delivered work are tied together. Every key defaults to `false` (no table, no finding); keys are snake_case or camelCase; a malformed entry (not a table, unknown key, non-boolean value) is `W322` and ignored.

```toml
[planning]
require_testcase_evidence = true   # W319: an active TestCase no PlanningItem's evidence names
check_commit_paths = true          # W320: a commit evidence entry touches none of the item's paths
require_commit_evidence = true     # W321: a done leaf item names no commit as evidence
```

```bash
syscribe -m model/ coverage --json        # testCasesWithoutPlanningEvidence: the W319 set, reported whether or not the gate is on
syscribe -m model/ validate --write-baseline accepted.json   # accept today's gap…
syscribe -m model/ validate --baseline-file accepted.json --deny W319   # …and fail only on new ones
```

**`require_testcase_evidence`** (`W319`, GH #456): each `status: active` TestCase that no `PlanningItem`'s `evidence: - ref:` names (by id or qualified name) — work done and tested but never recorded against a plan. Record it with `syscribe set <PI-id> evidence.add ref=<TC-id>`. Bare `coverage` (text) and `coverage --json` (the MCP `coverage` tool's document) list the same set as `testCasesWithoutPlanningEvidence`.

**Commit evidence** (GH #455). A PlanningItem `evidence:` entry may name the commit that delivered the work, beside `ref:` and `path:`:

```bash
syscribe -m model/ set PI-RTH-001 evidence.add commit=3f9c2a1   # checked first: refused if malformed, unknown or ambiguous
syscribe -m model/ set PI-RTH-001 evidence.add commit=8d41b0c2 repo=code   # a commit of another git repository (GH #588)
syscribe -m model/ log --item PI-RTH-001                        # the commits PI-RTH-001 names as evidence (--json too)
syscribe -m model/ steps PI-RTH-001 --json                      # each node's commits: {commit, sha, subject, status}
syscribe -m model/ context PI-RTH-001                           # evidence lines show the full sha and subject
```

`validate` resolves every non-waived `commit:` (7–40 hex) against the git repository containing the model, all distinct hashes in one `git cat-file --batch-check`: a malformed, unknown or ambiguous hash, or one naming a non-commit object, is `E728` (the message says which). Without git or outside a repository, resolution is skipped silently (a malformed hash is still reported). A resolving commit counts as evidence for `E719`. `check_commit_paths` (`W320`) compares each commit's changed files with the paths the item names — its `evidence: - path:` entries and, for each `evidence: - ref:`, that element's file, `implementedBy:` and `sourceFile:`; an item naming no path is not judged. `require_commit_evidence` (`W321`) wants at least one resolving commit on every done leaf. The MCP `log` tool takes `item` the same way.

When the code lives in another git repository — a submodule, or a sibling checkout with `repo_root` set to the common parent — the entry names it with `repo: <dir>`, a directory relative to the repository root (GH #588). The commit is resolved there (an unknown hash is `E728` naming that repository; `W320` reads its changed paths there), and a `repo:` that is malformed (including `..`), not a directory or not a git repository of its own is `E728` naming the path, never a fall-back to the model's repository. A `repo:` that is not checked out — its directory does not exist, normal in a partial checkout — is the warning `W334` naming the path (gate with `--deny W334`); the commit cannot be checked and counts as evidence like one where git cannot be run. `set … evidence.add commit=… repo=…` still refuses a repository that is not checked out: it records only a commit it could verify. `steps --json` adds `repo` (and `status: repo-unavailable` with a `problem`), `context` shows the repository beside the sha and subject. A commit in an amendment's `ref:` is still resolved in the model's repository.

## Writing safely: `--dry-run`, provenance in git, `log`, `--expect-hash`

Several people and agents can change one model on the mainline. These options are global — accepted by every command, before or after its name — and make each change previewable, attributable and safe against a concurrent edit.

```bash
syscribe -m model/ set REQ-X status=approved --dry-run                       # preview; nothing is written
syscribe -m model/ set REQ-X status=approved --by agent-1 \
    --reason "evidence TC-3 passed" --commit                                   # write it and commit just that change
syscribe -m model/ set REQ-X status=done --expect-hash blake3:ab12…            # refuse if REQ-X changed since it was read
syscribe -m model/ log REQ-X                                                   # who changed it, and why
syscribe -m model/ log --unattributed --since 2026-11-01                       # commits that bypassed the tool
```

| Option | Meaning |
|---|---|
| `--dry-run` | A command that writes files leaves the tree byte-identical and says what it would have written (`Would write …`, never `Wrote …`). Covers model edits, sidecars, generated exports and caches, and the pre-commit hook. |
| `--by <actor>` | Who is making the change (letters, digits, `.`, `_`, `-`; optional). With `--commit` it is the commit **author**; the committer stays the configured git user. `claim` and `log` keep their own meaning (the claimant; a filter). |
| `--reason <text>` | Why — recorded in the commit message. |
| `--commit` | Commit the files this command wrote, **and only those**, as one commit — so another actor's staged or unstaged work in the same working tree is never swept in. Also on when `.syscribe.toml` has `[provenance]` `commit = true`. Never on a dry run. A commit that fails leaves the change written and exits 1. |
| `--expect-hash <hash>` | Refuse (exit 1, nothing written) if the target file's BLAKE3 content hash differs — the `contentHash` shown by `show` and by the MCP `get_element` detail. Accepted by `set`, `claim`, `release`, `move`, `applies-when` and `scaffold-gherkin --fix` (anywhere else it is a usage error, not silently ignored); a check before the write, not a lock. |

**Git is the record.** A committed change reads `syscribe: set REQ-X status=approved`, the reason, and trailers `Syscribe-Command`, `Syscribe-Actor` and `Syscribe-Reason` (the actor and reason only when given). There is no separate log file. `log` lists the commits that touched the model; `log <element>` follows that element's file through renames and says what each commit changed in it (status moves, links, evidence). `--by`, `--since`, `--limit` and `--json` filter; `--unattributed` lists commits without the trailers — edits made by hand or without `--commit`. Committing is at file granularity, so two actors editing the same file before either commits share one commit. The decision and its rejected alternatives (a `changes.jsonl` file, sharded logs) are in `ADR-SYS-PROVENANCE-001`.

**Over MCP**, `create_element`, `update_element`, `move_element`, `delete_element`, `question`, `bind` and `scaffold` take `by`, `reason`, `commit` and `expect_hash`, and a committed write returns `commit`; `log` is a read tool. `mcp --read-only` hides exactly the tools not annotated read-only.

**`--json`** on `set`, `claim`, `release` and `move` prints one envelope instead of text: `{schemaVersion, ok, dryRun, command, wrote, wouldWrite, commit, messages, diff}`. Other commands' `--json` output is unchanged.

**Exit codes.** `0` success. `1` a usage error, an unknown element, or a refused write (a stale `--expect-hash`, an invalid value, a failed commit). `2` a tripped gate (`validate --deny …`, `check-staged`, `impact --fail-on-unreviewed`). `connectivity`, `follow` and `impact` also exit `2` on a usage error; every other command exits `1`. There is no other code.


## The agent policy: `[agents]` and `policy`

Conventions for automated editors — a planning item is not `done` without evidence, `approved` is a person's call, some paths are not for tools — can be declared once and enforced by the tool, instead of by convention.

```toml
# .syscribe.toml
[agents]
protected_paths     = ["model/Safety/**"]                       # repository-relative globs
human_only_status   = { Requirement = ["approved"], ADR = ["accepted"] }
human_only_answers  = true                                      # PlanningItem questions are answered by a person (unless `answerBy: any`)
require_before_done = ["validate", "evidence"]                  # before an agent sets a PlanningItem done
require_by          = true                                      # every model-writing command names its actor
sidecar_writers     = ["ingest-results"]                        # commands that may write a protected `.syscribe/**` (GH #469)
sidecar_audit       = "exempt"                                  # or "command": how `validate` audits commits of that sidecar
actors              = ["agent-*"]                               # git authors the audit counts as agents
audit_limit         = 200                                       # recent commits `validate` inspects
claim_ttl           = "24h"                                     # a PlanningItem claim expires this long after claimedAt (GH #485)
```

```bash
syscribe -m model/ policy                                        # the rules in plain words, and how this call is treated
syscribe -m model/ set REQ-X status=approved --by agent-1        # refused: a Requirement is approved by a person
syscribe -m model/ set REQ-X status=approved --as-human          # a person: allowed (recorded as Syscribe-As: human)
syscribe -m model/ set PI-X question.answer Q1 text=UART2 --by agent-1   # refused: a reserved question is answered by a person
syscribe -m model/ validate --deny W760,W761,W323                # fail on violations found in git history
```

**Who is an agent.** A change that names an actor (`--by`) and does not pass `--as-human`; over MCP every client is an agent, with no `--as-human`. The policy binds agents and leaves a person's edit alone, so a person at a terminal who names no actor is unaffected — which also means an agent that forgets `--by` is not bound. Always pass `--by` from an agent, or set `require_by`, which refuses any write to the model that names neither `--by` nor `--as-human` (checked up front for the known writers, and in the write layer for everything else). `--as-human` is a declaration, not a proof: this stops the mistakes automation makes, not a determined actor.

**What is refused** (exit 1, nothing written, the rule named, and how a person proceeds — also under `--dry-run`, so a dry run reports what a real run would be refused): writing a `protected_paths` match (a `move` is checked across every file it rewrites, and each operation of an `apply_changes` batch separately; the write layer guards the rest as a backstop), setting a `human_only_status`, and marking a PlanningItem `done` while `require_before_done` is unmet — `evidence` needs the item to raise no `E719` (a waived entry, one with a `rationale:`, is no proof; the refusal names it), `validate` needs the change to introduce no error. The item is judged as the write leaves it, so an MCP update that sets `evidence` and `status: done` together counts that evidence (GH #597). An item already `done` keeps its proof: a write that removes or waives the evidence it was done with (a new `E719` on it) is refused as well; a write to a done item that already had no proof is not (GH #603).

**File edits outside syscribe** (GH #485, `ADR-SYS-HARNESS-001`). An agent harness's own file tools (Claude Code's Write and Edit, an editor agent) do not go through syscribe's writers, so `protected_paths` is not enforced on them. `syscribe guard <path>…` applies the same rule to any path — the repository-relative and the model-relative spelling, the same refusal wording; exit `0` allowed, `1` with one reason per protected path, `--json` for scripts; a path outside the repository is allowed, and without `[agents]` everything is. It reads only `.syscribe.toml`. `guard --hook claude-code` is the adapter for Claude Code's `PreToolUse` hook: it reads the hook input on stdin, checks the `file_path` of `Write`/`Edit`/`MultiEdit` (`notebook_path`, else `file_path`, of `NotebookEdit`; backslashes read as `/`, a relative path against the input's `cwd`), prints a `permissionDecision: "deny"` object naming the rule and the glob for a protected path, prints nothing to allow (never `allow`, which would skip your permission prompts), lets every other tool through, and exits `2` — which blocks — on input or configuration it cannot read. Shell commands are not parsed; a protected file changed through a shell is refused when an agent commits it, by the `commit-msg` hook below, and a commit that skips the hooks is still reported as `W760`. `agent-guide --harness claude-code --write` merges the hook into `.claude/settings.json` (see [Agent harnesses](../model-guide/agent-harnesses.md)):

```json
{"hooks": {"PreToolUse": [{"matcher": "Edit|Write|NotebookEdit",
  "hooks": [{"type": "command", "command": "syscribe -m \"$CLAUDE_PROJECT_DIR/model/\" guard --hook claude-code", "timeout": 10}]}]}}
```

**The commit-time backstop** (GH #485). `check-staged --install-hook` installs a `commit-msg` hook beside the pre-commit one; it runs `check-staged --commit-msg <file>`, which refuses a commit (exit 1) when it is an agent's — a `Syscribe-Actor` trailer, or an author name matching `actors`, unless the message says `Syscribe-As: human`, exactly the audit's rule — and a staged path anywhere in the repository matches `protected_paths` (either spelling; the evidence sidecar exempt as the audit exempts it). The refusal names each path, its glob and how a person commits it; a person's commit is never refused. It covers every harness, hooks or not, and changes made through a shell.

**What `validate` audits.** From the last `audit_limit` commits that touched the model, agent-made ones (a `Syscribe-Actor` trailer without `Syscribe-As: human`, or an author matching `actors`) that changed a protected path (`W760`; the evidence sidecar under `.syscribe/` is exempt when `sidecar_writers` is set, since git cannot tell a listed command's write from a hand edit) or set a human-only status (`W761`); and `W762` for a malformed `[agents]` entry, which is ignored on its own while the rest still applies (a status the type does not have counts as malformed, so a typo cannot silently protect nothing). They are warnings — gate them with `--deny`. `agent-guide` and the MCP instructions state the policy to the agents it governs. The decision is `ADR-SYS-AGENTPOLICY-001`.

**Protecting recorded evidence** (GH #469). `protected_paths = [".syscribe/**"]` keeps agents from hand-editing recorded verdicts, but it also stops `ingest-results`. Name the command that may still write the sidecar, and choose how the audit treats its commits:

```toml
# CI ingests; nobody hand-edits (the common case)
[agents]
protected_paths = [".syscribe/**"]
sidecar_writers = ["ingest-results"]

# ... and also report a hand-edited sidecar that an agent committed: the pipeline must commit through --commit
[agents]
protected_paths = [".syscribe/**"]
sidecar_writers = ["ingest-results"]
sidecar_audit   = "command"
```

Only the listed commands may write under `.syscribe/` (never `.syscribe/scripts/`); every other agent write there is refused with exit 1 and the rule named, `--dry-run` writes nothing (the run history included), and a protected history is refused before the sidecar is written. `sidecar_audit` only matters with `sidecar_writers`, because the audit reads git and git cannot tell an ingest from a hand edit: `"exempt"` (default) never reports a commit of the sidecar, so a hand-edited verdict an agent commits goes unnoticed; `"command"` reports it (`W760`) unless the commit's `Syscribe-Command` trailer, which `--commit` writes, names a listed writer, so a pipeline that commits with plain `git commit` is reported too. The trailer is commit-message text, so this is a guard rail, not proof. Any other value is `W762` and `"exempt"` applies. A refused sidecar write names `sidecar_writers` in its message, so an agent that hits it learns what a person must set; `syscribe help policy` has the full recipes and the message-to-fix table.

**Questions reserved to a person** (GH #457, `REQ-TRS-AGENTPOL-004`). A PlanningItem question may say `answerBy: human` (only a person answers it) or `answerBy: any`; `human_only_answers = true` makes `human` the default for every question, and a question's own `answerBy` always wins, so `answerBy: human` works without any `[agents]` table and `answerBy: any` opens one question to agents under the policy. An agent's change that answers a reserved question — sets `answer`/`answeredBy`/`answeredAt`, moves it to `answered`, creates it answered, or lifts the reservation — is refused naming `human_only_answers`, by `set … question.answer` and by every MCP write tool (the check sits in the CLI write layer and the MCP guarded write, and also refuses a dry run). An agent can still `question.add` what it needs decided. `validate` raises `W323` when a reserved question's answer was written by an agent: its `answeredBy` matches `actors`, or the commit that last changed the answer is agent-made by the rule above (an uncommitted or unversioned answer cannot be attributed and raises nothing). `questions --json` adds `answerBy` (`human`/`any`, default applied) to every question and `answerProvenance: {by, agent, at, commit}` to an answered one whose commit git records, so a project script can check who answered; the text table marks reserved questions *(for a person)*.
