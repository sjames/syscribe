---
type: ADR
id: ADR-SYS-FEATLIFE-001
name: "A feature has a lifecycle: optional status (proposed, active, deprecated, retired) and replacedBy: on a FeatureDef, checked against the Configurations that select it"
status: accepted
tags:
  - variability
  - feature-model
  - product-line
---

## Context

GH #620 item 3, from the PLE standards review of 2026-12-22. The feature catalogue of a product
line changes: features are added, superseded and withdrawn while products that use them are still
built and maintained. Syscribe gives a `FeatureDef` no way to say so. The catalogue can only add a
feature or delete it, and deleting one breaks every `Configuration`, `appliesWhen:` and
`requires:` that names it (`E239`, `E209`, `E212`) in one step, with no period in which product
owners are told to migrate.

### What exists today

Checked on main at c92b0fe7 (binary 0.67.0-dev):

- `status:` on a `FeatureDef` is accepted **silently with any value**: a scratch copy of
  `examples/staged-configuration` with `status: deprecated` on `Features::Propulsion` validates
  with 0 findings, and nothing reads the field. `replacedBy:` on a `FeatureDef` is `W047`.
- No `FeatureDef` and no `featureTree:` entry in `model/`, `model_gti/`, `model_auto/` or
  `examples/` carries `status:` (36 `FeatureDef` files in `examples/`, 13 in `model/`, the
  `model_gti/` sheet).
- `Configuration` already has a lifecycle: `draft · review · approved · released · retired`
  (spec §9.8), and `derivedFrom:` needs an `approved`/`released` base (`E215`).
- The glossary `Term` already has `status: draft · approved · deprecated` with `replacedBy:`
  (`E130`, `W117` for a deprecated Term used in a requirement): the format has a precedent for a
  deprecated item that names its successor.
- `feature-check --deep` reports dead features (`E224`) and dead elements (`W021`); `W011`
  (an optional feature selected by no Configuration) and `W024` (an orphan feature) read every
  feature alike.
- Baselines (`ADR-SYS-BASELINE-001`) seal full element content, so a `FeatureDef` change inside a
  released baseline's scope is already `E520`.

### Standards and tools

The owner's requirement: variability work is checked against ISO/IEC 26580/26550/26558,
pure::variants, Gears, FeatureIDE and Kconfig, and divergences are justified.

| Source | Feature lifecycle | Syscribe position |
|---|---|---|
| ISO/IEC 26580:2021 (feature-based PLE) | Treats the feature catalogue as a managed asset whose changes go through change management (cited by GH #620 as §8.3; the clause text was not re-checked for this ADR) | Adopted: the catalogue entry carries its own state, so a change of state is reviewed, versioned and baselined with the model |
| ISO/IEC 26550:2015 (reference model) | Domain assets are evolved and their use by member products is managed across domain and application engineering | Adopted: the checks run where domain (the feature) meets application (the Configuration) |
| ISO/IEC 26558:2017 (variability modelling) | Variability model and the traces from it to assets are maintained together | Adopted: `appliesWhen:` and `requires:` that depend on a withdrawn feature are reported |
| pure::variants | No lifecycle state on a feature was found in its public documentation; user-defined feature attributes and model versioning are the documented route (to be confirmed against the vendor manual) | Divergence: a fixed field rather than a project attribute, so every tool reads it the same way |
| BigLever Gears | No feature deprecation state was found in its public material; the feature catalogue and product feature profiles are versioned as a whole (to be confirmed) | Divergence as for pure::variants |
| FeatureIDE | No status field. Thüm, Batory, Kästner, *Reasoning about edits to feature models* (ICSE 2009) classifies an edit as refactoring, generalisation or specialisation; removing a feature specialises the product line | Adopted: retiring a feature is a specialisation, checked by the existing SAT analysis (decision 4) |
| Kconfig / Kbuild | `depends on BROKEN` (a symbol that cannot be enabled), "(DEPRECATED)" in a prompt by convention, and the `transitional` attribute (Linux commit f9afce4f32e9, 2025, `Documentation/kbuild/kconfig-language.rst`): an old symbol is still read from an existing `.config` but not written to a new one, for a rename | Adopted: `retired` is `depends on BROKEN` (no product may select it); `replacedBy:` with `deprecated` is the rename path of `transitional`. Divergence: Syscribe never rewrites a Configuration silently (decision 7) |
| SysML v2 | No lifecycle on a feature or a variation | Extension, as `bindingTime:` is (`ADR-SYS-BT-001`) |

## Decision

1. **`status:` on a `FeatureDef` and a `featureTree:` entry.** Optional, one of
   `proposed · active · deprecated · retired`; absent means `active`. Any other value is the generic
   `E007`.

   | Status | Meaning | Selectable | Analysis |
   |---|---|---|---|
   | `proposed` | In the catalogue for review; no released product relies on it yet | yes | unchanged |
   | `active` | Normal (the default) | yes | unchanged |
   | `deprecated` | Supported for existing products; new products are told to use `replacedBy:` | yes | unchanged |
   | `retired` | Withdrawn; no product may contain it | no | deselected in every product (decision 4) |

   The status is the feature's own. It is not inherited by children: a child of a retired parent
   is made unselectable by the feature tree itself (child implies parent), which the analysis
   reports (decision 5).

2. **`replacedBy:`** — a string or list of `FeatureDef` references (qualified name, `FEAT-*` id,
   or a `featureTree:` dotted path within the same sheet, resolved like `requires:`). Allowed on a
   `deprecated` or `retired` feature. Unresolved, not a `FeatureDef`, the feature itself, or set on
   a `proposed`/`active` feature: **`E258`**. A replacement that is itself `retired` is `E258`
   too; one that is `deprecated` is allowed (a chain), and readers follow it to the first
   non-deprecated feature.

3. **Configuration checks** (in `validate`, on the Configuration's file, over its **effective
   selection** — `ADR-SYS-CFGVAL-002` — so a feature implied by a selected child counts; the message
   says when it is implied, by which child):
   - **`W236`** — a Configuration whose status is `review`, `approved` or `released` selects a
     `deprecated` feature. The message names `replacedBy:`. Gateable with `--deny W236`.
   - **`W237`** — a Configuration whose status is `approved` or `released` selects a `proposed`
     feature.
   - **`E246`** — a Configuration whose status is not `retired` selects a `retired` feature
     (drafts included: a retired feature is not buildable).
   - A `retired` Configuration is checked for none of these: it records a product that is no
     longer built.

4. **Analysis.** Every SAT- and evaluation-based reader adds "not F" for each `retired` feature F:
   `feature-check --deep`, `--count`, `--enumerate`, `configure`, `residual`, the browser
   configurator and `ADR-SYS-SAMPLE-001` sampling. A retired feature is therefore never reported as
   dead (`E224`) itself. `proposed` and `deprecated` change no analysis.

5. **What depends on a retired feature** — **`W241`** (draft-suppressed on the dependent element):
   - a non-retired feature that is dead only because of the retirement (dead with "not F" added,
     selectable without it): a mandatory member of a retired parent's subtree, a child of a retired
     parent, a feature whose `requires:` names a retired feature. Reported by `validate` for the
     direct cases (parent chain, `requires:`) and by `feature-check --deep` for every case, in place of
     `E224`, naming the retired feature; the remedy is to retire it too or change the constraint;
   - an element whose effective `appliesWhen:` is false in every product once the retired features
     are deselected (three-valued evaluation with retired features false), so the design element is
     dead. `feature-check --deep` keeps `W021` for an element dead for any other reason.

   A `deprecated` feature raises nothing on its dependants; readers list them (decision 6).

6. **Readers.** All additive:
   - `show <FEAT>` and `feature <F>` print the status, `replacedBy:` (resolved), and the
     Configurations that select it grouped by their status;
   - `features` marks deprecated and retired features; `configure` marks them and offers no retired
     feature as a free choice;
   - the `/features` browser editor shows a status badge, lets the editor set `status:` and
     `replacedBy:` through the guarded-write engine, and its configurator shows retired features
     greyed and unselectable and deprecated ones with their replacement;
   - the generator contract (`ADR-SYS-GEN-002`) gains `lifecycle` (`{status, replacedBy}`) on a
     `features[]` item, **omitted for an active feature**, so the `contractHash` of a model without
     lifecycle fields does not change;
   - `W011` and `W024` skip a retired feature: being in no Configuration is what retired means.
   - `set <FEAT> status=deprecated` and `set <FEAT> replacedBy.add <ref>` work on a `FeatureDef` file;
     a `featureTree:` entry is edited in its sheet (the browser editor or by hand).

7. **No automatic migration.** Syscribe never rewrites a Configuration or a gate to follow
   `replacedBy:`. The owner of each product decides (question 6).

8. **No lifecycle state machine.** Any status may follow any other; un-retiring a feature is an
   ordinary edit. The history is the git history, and a status change inside a baseline's scope is
   baseline drift like any other content change.

9. **Additive.** Absent status is `active`; no model in the repository declares one; no migration
   is needed.

## Consequences

- A catalogue can withdraw a feature in two reviewed steps (deprecate, then retire) instead of a
  deletion that breaks every reference at once.
- **Baselines.** `status:` and `replacedBy:` are part of the full content a baseline seals, so
  deprecating a feature inside a released baseline's scope is `E520`, which is correct: the release
  froze that catalogue. A `frozenScope` `status:` filter now selects features by lifecycle. The
  suspect projection already excludes `status`, so a lifecycle change alone raises no `W090`.
- **Evidence.** A retired feature is in no valid product, so the projections, slices and transfer of
  `ADR-SYS-EVXFER-001` never contain it; nothing changes for existing results.
- **Behaviour change for external models.** A `FeatureDef` that already carries a `status:` outside
  the vocabulary becomes `E007` (none in this repository). The release notes say so.
- New codes `E246`, `E258`, `W236`, `W237`, `W241` are registered in `prompts/spec/validation.md` and
  `docs/validation/rules.md`; spec §9.6 and §9.6a gain the fields; `syscribe help FeatureDef`,
  `template FeatureDef` and the agent guide name them.
- No code is written under this ADR until it is accepted. Requirements `REQ-TRS-FEATLIFE-000..006`
  are drafts.

### Relation to the other GH #620 decisions

- **`ADR-SYS-SAMPLE-001` (t-wise sampling)** samples over selectable features: a retired feature is
  excluded from the interaction universe by decision 4, and a deprecated one is (by that ADR's
  question) left in or out. Implementing this ADR first fixes the universe sampling works on.
- **`ADR-SYS-GEN-003` (runtime guards)**: a retired feature is closed and deselected, so no guard
  reads it; the contract's `lifecycle` lets a generator mark a deprecated runtime flag (aconfig and
  OpenFeature have no such marker; a generator reports it in `diagnostics` or a comment).

## Alternatives considered

- **Delete the feature (status quo).** One commit breaks every Configuration and gate that names it,
  with no notice to product owners. Rejected.
- **A project attribute** (`custom_fields:`, or a `[types]`-style user field). No reader could act
  on it: the analysis and the Configuration checks need a known meaning. Rejected.
- **Reuse `draft · approved · deprecated · retired`** (the words other types use). A feature is not
  approved in the sense a requirement is; `proposed`/`active` say what a catalogue entry is.
  Kept as question 1.
- **Retire by `appliesWhen: "false"` or a `requires:` on an impossible feature** (the Kconfig
  `depends on BROKEN` idiom). It works in the solver but hides intent from every reader and from the
  Configuration checks. Rejected.
- **Inherit status down the tree.** Makes a child's state depend on where it sits; the SAT analysis
  already derives the effect and reports it (decision 5). Kept as question 4.

## Owner decisions (2026-12-23)

The owner chose the recommended option (marked in the list below) on every question on 2026-12-23.


1. **Vocabulary.**
   - **(a) Recommended:** `proposed · active · deprecated · retired`, absent = `active`.
   - (b) `draft · approved · deprecated · retired`, the words other Syscribe types use.
   - (c) Only `deprecated · retired` (no `proposed`; absent = in use).
2. **Which Configurations warn for a deprecated feature (`W236`).**
   - **(a) Recommended:** `review`, `approved` and `released`. Draft-suppressed as elsewhere;
     released products are the ones whose owners have to migrate, and the code can be gated.
   - (b) `approved` and `released` only (the wording of GH #620).
   - (c) Every status except `retired`, drafts included.
3. **Severity for a retired feature (`E246`).**
   - **(a) Recommended:** an error on every Configuration that is not `retired`, drafts included.
   - (b) An error on non-draft Configurations, a warning on drafts.
4. **Children of a retired parent.**
   - **(a) Recommended:** no inheritance; the analysis derives that they are dead and `W241` asks to
     retire them explicitly, so each catalogue entry states its own status.
   - (b) A retired parent retires its subtree implicitly.
5. **A `proposed` feature in an approved or released Configuration (`W237`).**
   - **(a) Recommended:** a warning, as specified in decision 3.
   - (b) No check: `proposed` is a label only.
6. **Migration help.**
   - **(a) Recommended:** readers only (`feature <F>` lists who selects it and the replacement).
   - (b) A command `features replace <old> <new> [--dry-run]` that rewrites `features:` keys and
     `appliesWhen:` operands through the guarded-write engine.
7. **Selection basis for the Configuration checks.**
   - **(a) Recommended:** the effective selection (implied parents and mandatory members count).
   - (b) Explicit `features:` entries only.
