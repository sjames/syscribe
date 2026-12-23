# params — the late-bound parameter file

## SYNOPSIS
    syscribe -m <root> params export --config <Configuration> [--stage <stage>]
                                     [--out FILE] [--schema FILE] [--allow-open]
    syscribe -m <root> params check <FILE> --config <Configuration> [--stage <stage>]
                                     [--deny <CODES>] [--json]

## DESCRIPTION
A system whose parameters are bound at `load` or `runtime` needs a file to read them
from. `params export` generates it from the model (ADR-SYS-BT-001, spec §9.7–§9.8), so
the model stays the single source of truth; the file is never read back into it.

The file is YAML with two sections, keyed by stable `FEAT-*` id:

    features:      one boolean per feature toggle whose binding window contains the stage;
                   a feature no stage has decided yet is written `false  # undecided`
    parameters:    FEAT-id → parameter name → value, for every parameter of a selected
                   or undecided feature whose window contains the stage (a later stage
                   can still select an undecided one, so the system needs its values);
                   a mandatory feature no Configuration names, and a parent of a
                   selected child, count as selected

Each value is the effective value for the Configuration: its own or inherited binding,
the fixed `value:`, its driver's value (`drives:`, or a deprecated `bindTo:`), the
`default:`, then the `fallback:`. A
trailing comment carries unit, range, source (an override of an ancestor's value reads
`overrides <CONF>: <value>`, GH #626) and fallback. A parameter that is
`derivedFrom:` an expression is the system's to compute and is not in the file. The
header names the Configuration, the stage and a `projection-hash` (blake3) of the
whole contract — each item's value, state and openness, so an undecided and a
deselected feature give different hashes; keys are sorted, so two exports of the same
model are byte-identical. The file is the stage-filtered view of the resolved
variability contract generator plugins receive (`syscribe help generate`, GH #592): the
two never disagree. A file exported by syscribe 0.66 or earlier reports W751 once and
needs regenerating.

`export` fails, naming each, when a required parameter has no value, default or
fallback; `--allow-open` writes an explicit `null` placeholder marked `OPEN` instead.
`--schema FILE` also writes a JSON Schema (2020-12) for the file.

`check` validates a values file against the same contract: an unknown key (E760), a
wrong type (E761), a different value for a fixed parameter (E204), a value outside
`range:` (E205) or `enumValues:` (E206), a missing or still-open required parameter
(E762), and a file generated from a different model state (W751, gateable with
`--deny W751`). The stage defaults to the one in the file's header. Exit 1 on any error,
2 when a `--deny`'d warning is present.

`check` also judges the file as a product (REQ-TRS-BT-040): its toggles and values,
together with what the Configuration has closed, must satisfy the feature model, with
the same evaluation `validate` uses and the one effective selection (an unnamed
ancestor of a selected feature and a mandatory member of a selected parent are
selected). A broken parent, mandatory, group-cardinality, `requires:` or `excludes:`
rule is E763, naming the features and the code `validate` gives the rule (E216–E220,
E244). Every applicable `parameterConstraints:` entry is evaluated on the file's values,
with derived parameters computed from them: a broken one is E764, or W755 for
`severity: warning` (gateable with `--deny W755`). The file is the only source of the
parameters it carries: one it leaves unset or `null` has no value, and an entry that
reads it is listed as *undetermined* (JSON `undetermined[]`) — not a failure.

A toggle written `false  # undecided` (as `export` writes one a staged Configuration
leaves undecided) is unknown, not a decision. A feature rule over it is E763 only when
it is broken whatever the undecided toggles become; one that some of their values break
is listed as *undetermined* (JSON `undeterminedRules[]`: `kind`, `label`, `features`,
`undecided`) — not a failure — and so is a `parameterConstraints:` entry that applies
only with an undecided feature. So a staged export of a valid Configuration passes. A
plain `false`, a `true`, and every toggle of a JSON or flow-style file (which carry no
comment) are decisions.

With `--json`, each E763, E764 and W755 finding and each `undetermined[]` and
`undeterminedRules[]` entry carries `guard`: the id of the runtime guard the generator
contract lists for that rule (`syscribe help generate`, `guards[]`) — the constraint id, or
`rule:<kind>:<FEAT-id>[:<FEAT-id>]` for a feature rule. A guard's `expr` is false exactly
when `check` reports its `guard`, so `check` is the reference a generated guard is tested
against (GH #620).

## OPTIONS
    --config <Configuration>   the Configuration, by CONF-* id or qualified name (required)
    --stage <stage>            the stage (default: the Configuration's bindingStage)
    --out FILE                 write the YAML here instead of stdout
    --schema FILE              also write the JSON Schema
    --allow-open               emit placeholders instead of failing on unresolved parameters
    --deny <CODES>             (check) comma-separated warning codes that fail the check
    --json                     (check) machine-readable result, schema `params-check` (see `syscribe schema`); exit codes unchanged

## EXAMPLES
    syscribe -m examples/staged-configuration/model/ params export --config CONF-UAV-FLIGHT-001
    syscribe -m examples/staged-configuration/model/ params export --config CONF-UAV-DEPLOY-001 --stage runtime

## SEE ALSO
    residual, configure, binding-times, generate (`variability`), validate
