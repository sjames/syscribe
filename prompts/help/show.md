# show — element details and documentation

## SYNOPSIS
    syscribe -m <root> show <qname|id> [--config <CONF>] [--json] [--no-related]

## DESCRIPTION
Prints an element's frontmatter fields (type, status, integrity level, extRef,
domain, …), its inline usage entries (the SysML `features:` list — not PLE
features, which are `FeatureDef` elements), and its documentation body. Accepts a qualified
name (Pkg::Sub::Name) or a stable id (REQ-*, TC-*, SG-*, …). User-defined links
(`links:`) appear as one `links.<type>` row per link type.

A `Configuration` gets a `## Feature selections` table of its effective selection (spec §9.8,
ADR-SYS-CFGVAL-002): an entry it inherits is marked `(inherited)`, an own entry that changes the
value of the nearest `derivedFrom:` ancestor naming it `(overrides <CONF>: <value>)` with that
ancestor's value (ADR-SYS-CFGVAL-003), a derived abstract value `(derived …)`, and a feature it does
not name but the feature tree selects `(implied by <child>)` (an ancestor of a selected feature) or
`(mandatory)` (a mandatory member of a selected parent, or a mandatory top-level feature). The
`## Parameter values` table gives the same source for each value (`overrides <CONF>: <value>`).
`--json` adds `featureSelections`: one item per selection with `feature`, `selected`, `source`
(`kind`: own, override with `from` and `was`, inherited, abstract, implied, mandatory) and `stage`.

An `ADR` or `Requirement` with `amendments:` (GH #454) gets an `## Amendments` table before
the documentation body — one row per well-formed entry in authored order: Date, Kind
(`clarification`/`scope-change`), By, Reason, Ref. Add an entry with
`set <id> amendment.add`.

Value references (GH #452): each `{{Elem.attr}}` in the documentation body — outside code,
but inside ```gherkin scenarios — is printed as the attribute's current value followed by
its unit (`{{PolicydBounds.snapshotFixedBytes}}` → `47244 B`). The file keeps the raw form;
an unresolvable reference is printed as written (`validate` reports it as `E331`).
`refs Elem.attr` lists every use and every copied value.

Values that differ between products (GH #601). The `## Features` table (the `features:` usage
entries) has `Value` and `When` columns: each entry's `value:` (else `default:`) with its unit, and its own `appliesWhen:`. An
*alternative group* (same-name entries gated by `appliesWhen:`) is listed one row per alternative,
each with its value and condition; a value bound to a feature parameter is shown with its
placeholder (`{{Features::Inv.limitV}} V`). Without `--config` a value reference to either stays as
written in the body. `--config <CONF>` shows the element as projected onto that Configuration:
gated entries reduced to the product's, bound values and feature placeholders substituted, value
references rendered with the product's values; a `config` row says so. `contentHash` stays the
base file's (an edit with `--expect-hash` is still checked against the file). An element gated out
of the Configuration is an error (exit 1).

Binding time of an entry (GH #612, `ADR-SYS-BT-002`). An entry has no binding time of its own:
its value is decided when the feature parameter it is bound to is, its presence when the PLE
features that gate it are. Without `--config`, a bound value is followed by its parameter's window
(`{{Features::Propulsion.maxCurrentA}} A [load..runtime]`) and a gating PLE feature that declares
a window by it (`not Features::Telemetry [load..runtime]`). With `--config`, only what is still open
at the Configuration's stage is marked: a value with its source and what is left of the window
(`40 A (default; open, load..runtime)`; `20 Hz (initial; open at runtime)` for a value a
`runtime`-stage Configuration set; `unbound` when nothing supplies one), an undecided gate
`(undecided)`, and a decided gate an open feature can still change `(open)`. A model with no
windows and no staged Configuration shows exactly as before.

Realisation stage (GH #616, `ADR-SYS-BT-003`). A design element with an effective `realisedAt:`
(its own, its `typedBy:` definition's, or its `supertype:` chain's) has a `## Realisation` section:
the stage, then each feature or parameter it consumes — through its gate, an entry's gate, a
`{{…}}` placeholder or a `consumedBy:` — with its window (`parameter
Features::Propulsion.motorKV [compile..load] through a placeholder`). A `FeatureDef` with a build
variable on a windowed item shows the derived build stage (`realisedAt: compile (derived …)`).
With `--config`, an item the Configuration decides later than the stage, or leaves open there, is
marked `late` (the finding `validate` raises is `E766`). `--json` adds `realisation`:
`{stage, derived, consumes: [{item, kind, window, via, decidedAt?, late?}]}` (`late`/`decidedAt`
only with `--config`); absent for an element that consumes nothing.

Feature lifecycle (ADR-SYS-FEATLIFE-001). A `FeatureDef` that is not active has a `## Lifecycle`
section: its status, `replacedBy:`, the replacement at the end of the chain, and the Configurations
that select it grouped by their status; `--json` adds `lifecycle`
(`{status, replacedBy, replacement, selectedBy}`), absent for an active feature.

`--json` prints the element as MCP `get_element` with `detail` returns it (`qname`, `id`, `type`,
`name`, `status`, `file`, `doc`, `frontmatter`, `contentHash`), plus `schemaVersion`; the JSON is the
published contract `show` (see `syscribe schema show`). With `--config` it adds `config` and
`entryBindings`: one `{path, binding}` per gated or bound entry (absent ones too), `binding` being
`{open, presence (present|absent|undecided), value {parameter, source, stage, decidedBy},
dependsOn [{item, kind, window, state, open}]}`.

After the documentation body come the §3.10 annotations attached from other files:
one `## Documentation (<locale>)` section per locale variant (`locale:` +
`qualifiedName:`), and one `## Note: <name>` section per `about:` comment that lists
the element (with the comment's source file and locale). A `localeDocs` / `notes`
row in the field table summarises them.

For a package (`Package`/`LibraryPackage`/`Namespace`) — or any element that owns
child elements in the directory tree — a `## Members (N)` table lists its **direct**
children (Element = stable id else qualified name, Type, Name, Status), sorted by
qualified name and generated from the loaded model, never from the `_index.md` prose.
An empty package shows `## Members (0)` and `_(no members)_`. `--no-related` does not
suppress it.

Ends with a type-appropriate "Related:" footer suggesting the traceability
commands that answer the natural next questions about this same element —
`trace`/`who-verifies`/`impact`/`refs` for a `Requirement`; `impact`/
`connectivity`/`n2`/`refs` for an architecture element (`PartDef`/`Part`/…);
just `impact`/`refs` for everything else. Text-mode only.

## OPTIONS
    --config <CONF> Show the element as projected onto a Configuration (id or qualified name).
    --json          Print the element as JSON (with --config: entryBindings).
    --no-related    Suppress the "Related:" footer (scripting/piping).

## EXAMPLES
    syscribe -m model/ show UAV::Avionics::FlightController
    syscribe -m model/ show REQ-UAV-NAV-001
    syscribe -m model/ show REQ-UAV-NAV-001 --no-related
    syscribe -m model_gti/ show System::Hardware::ControlBoard --config CONF-GTI-US-M3-001   # one product's values
    syscribe -m model_gti/ show System::GridTieInverter --config CONF-GTI-US-M3-001 --json   # each gated entry's derived binding

## SEE ALSO
    links, refs, trace, find, ls, lint-docs
