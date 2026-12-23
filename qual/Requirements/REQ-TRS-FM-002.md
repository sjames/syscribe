---
id: REQ-TRS-FM-002
type: Requirement
name: feature-check shall validate requires/excludes resolution and satisfaction, and flag dead or always-on optional features
status: draft
reqDomain: software
verificationMethod: test
---

The `feature-check` command ([[REQ-TRS-FM-001]]) **shall** enforce the following feature-model structural rules:

| Code | Condition |
|---|---|
| `E212` | A `FeatureDef.requires:` or `FeatureDef.excludes:` entry does not resolve to another `FeatureDef` |
| `E219` | In some `Configuration`, a **selected** feature's `requires:` target is **not** selected (cross-tree implication violated) |
| `E220` | In some `Configuration`, a **selected** feature's `excludes:` target **is** also selected (mutual exclusion violated) |
| `W011` | A `FeatureDef` with `groupKind: optional` is selected in **zero** `Configuration` files (possible dead feature) |
| `W012` | A `FeatureDef` with `groupKind: optional` and no `mandatory: true` is selected in **every** `Configuration` (should likely be `mandatory: true`; see [[REQ-TRS-FM-007]]) |

Selection state for a feature is read from each `Configuration.features:` map (a feature absent from the map is treated as not selected, except that an ancestor of a selected feature is implied selected and a feature still open in a `draft` or staged Configuration is unknown). `E219`/`E220` are reported against the offending `Configuration`; `E212` against the declaring `FeatureDef`; `W011`/`W012` against the `FeatureDef`.

The group-tree rules — `E216` mandatory feature not selected, `E217` alternative group out of bounds, `E218` `or` group or explicit `cardinality:` out of bounds, `E244` feature selected while its parent is set to `false` — are implemented for every `Configuration` by `validate` and reported by `feature-check` as well (`REQ-TRS-CFGVAL-001`, `REQ-TRS-CFGVAL-002`, `ADR-SYS-CFGVAL-001`). A `draft` or staged Configuration with features still open is reported only for violations no completion can repair.

`E210`/`E211` (two-level satisfies completeness) are retired and never emitted (`ADR-SYS-HPLE-002`).

**Source:** §9.6, §9.11.

**Acceptance criteria:** For each of `E212`, `E219`, `E220`, `W011`, and `W012`, a crafted feature model triggering exactly that condition produces a finding with that code under `feature-check`; a clean feature model produces none of them.
