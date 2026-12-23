# configure — assisted configuration

## SYNOPSIS
    syscribe -m <root> configure <Configuration> [--stage <stage>] [--open] [--json]

## DESCRIPTION
Reports whether a Configuration is a valid product, which of its open features are
forced vs free, and where each selection comes from. Exits non-zero if the selection is
contradictory.

The Configuration is read as `validate` reads it (ADR-SYS-CFGVAL-002, spec §9.8
*Effective selection*): its effective selection — own and inherited `features:` entries,
derived abstract values, and what the feature tree implies (an unnamed ancestor of a
selected feature, an unnamed mandatory member of a selected parent, a mandatory
top-level feature) — is fixed; a feature in its open set (every feature a `draft`
Configuration leaves unnamed, or one a staged Configuration leaves to a later stage) is
open; every other feature is deselected. So for a complete Configuration `satisfiable`
means valid (no `E216`–`E220`/`E244`, no `E225`), and forced/free list the open features
only — none for an `approved` unstaged Configuration.

`--open` reads the Configuration as a partial assignment instead: the features it (or a
`derivedFrom:` ancestor) names are fixed and every other feature is open, so forced/free
show what its choices imply and what remains free. `--json` carries `reading` (`closed`
or `open`).

The selections are listed with their source — own, an override of a named ancestor's value,
inherited from a named ancestor, abstract (follows the concrete features), implied by a
selected child, or mandatory — and every effective parameter value with its provenance — own,
an override (`kind: "override"`, with `from`, the nearest `derivedFrom:` ancestor that names the
key, and `was`, the value it gave; ADR-SYS-CFGVAL-003), inherited from a named
`derivedFrom:` ancestor, a `subConfigurations:` tier, `drives <driver>` (the parameter whose
`drives:` names it; `bindTo <driver>` for a deprecated `bindTo:`), a derived expression,
fixed, or default — and the stage it was bound at (`bindingStage:`, ADR-SYS-BT-001).
`--json` carries them as a `provenance` object (`bindingStage`, `selections`,
`parameters`).

`--stage <stage>` restricts the forced/free report to features whose binding window
contains the stage (a feature with no window is unrestricted); an unknown stage is a
usage error. `--json` then carries `stage`. See `residual` for what remains open.

Feature lifecycle (ADR-SYS-FEATLIFE-001): a `retired` feature is deselected in every product, so
it is never offered as forced or free, and a Configuration that selects one is unsatisfiable with
the conflict `feature 'X' is retired` (`validate` reports it as `E246`). The text lists
`- retired (deselected in every product): …` and `- deprecated: X — use Y`; `--json` carries
`retired` (qualified names) and `deprecated` (`[{feature, replacement}]`) when there are any.

## EXAMPLES
    syscribe -m model/ configure CONF-UAV-DELIVERY-001
    syscribe -m model/ configure CONF-UAV-DELIVERY-001 --open --json

## SEE ALSO
    feature-check --deep, features, validate --config, show <Configuration>
