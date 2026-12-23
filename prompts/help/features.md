# features — feature-model overview

## SYNOPSIS
    syscribe -m <root> features [--json]

## DESCRIPTION
Prints the feature model as a tree: each FeatureDef's groupKind, requires/
excludes, parameters, and a "selected in N/M configurations" rollup.
A feature that is not active is marked `[proposed]`, `[deprecated → <replacement>]` or
`[retired]` (ADR-SYS-FEATLIFE-001); `--json` adds `lifecycle`
(`{status, replacedBy, replacement}`) to such a feature, and omits it for an active one.

## EXAMPLES
    syscribe -m model/ features

## SEE ALSO
    feature, feature-check, matrix --features
