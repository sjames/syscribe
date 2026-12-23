# feature-check — holistic feature-model validation

## SYNOPSIS
    syscribe -m <root> feature-check [--json]
        [--deny <CODES>] [--max-warnings <N>] [--warnings-as-errors] [--summary]
        [--deep] [--count] [--enumerate] [--prove <dir>]

## DESCRIPTION
Validates the feature model as a whole (separate from `validate`): requires/
excludes resolution, dead/always-on optional features, circular derivedFrom,
driven-parameter ranges (drives:, or a deprecated bindTo:; E202), parameterConstraints,
binding-time ordering, and orphan features (W024). It also reports configuration
validity as `validate` does (E216-E220, E244: mandatory, group cardinality, parent,
requires/excludes per Configuration). A requires:/excludes: target that is a FeatureDef
of a lower tier consolidated through subConfigurations: is not E212 and is judged
against the consolidated Configurations' selections (E219/E220, ADR-SYS-HPLE-002).
With --deep, runs SAT-backed analysis over the whole configuration space; its
E225 is raised only for what the direct checks do not already report, and also
covers a cross-tier constraint (the consolidated selections are fixed facts; the
lower feature trees are not explored).
The realisation-stage checks (`realisedAt:` and the build stage against the windows of what
they consume: E765, W758, E766; GH #616) belong to `validate`, not to feature-check.
Feature lifecycle (ADR-SYS-FEATLIFE-001): --deep, --count and --enumerate deselect every
`status: retired` feature. A retired feature is never E224; a feature or element that is in
no product only because of a retirement is W241 (naming the retired feature) in place of
E224/W021. W011 and W024 skip retired features. The per-Configuration lifecycle checks
(E246, W236, W237) belong to `validate`.

## OPTIONS
    --deny <CODES>         Treat the listed warning codes as gate failures (exit 2);
                           comma-separated or repeated, also --deny=<CODES>.
    --max-warnings <N>     Gate failure (exit 2) when more than N warnings remain.
    --warnings-as-errors   Every warning is a gate failure (exit 2).
    --summary              Text output: print finding counts per code and severity instead
                           of each finding (as `validate --summary`). --json is unchanged.
    --deep           SAT analysis: void model, dead/core/false-optional features,
                     full-semantics configuration validity, with explanations.
    --count          Number of valid configurations.
    --enumerate      List the valid configurations.
    --prove <dir>    Write DIMACS CNF for each UNSAT finding.
    --json           Machine-readable output.

## EXAMPLES
    syscribe -m model/ feature-check
    syscribe -m model/ feature-check --deep
    syscribe -m model/ feature-check --count
    syscribe -m model/ feature-check --deny W024 --max-warnings 0

## EXIT CODES
    0  no errors and no gate tripped (also: dormant, with a notice, when the model
       has no feature model)
    1  error-severity findings, or a usage error (e.g. a non-integer --max-warnings)
    2  no errors, but a warning gate tripped (--deny / --max-warnings /
       --warnings-as-errors)

## SEE ALSO
    features, feature, configure, matrix --features, spec validation
