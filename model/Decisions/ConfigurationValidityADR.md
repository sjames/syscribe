---
type: ADR
id: ADR-SYS-CFGVAL-001
name: "Plain validate checks every Configuration (bill-of-features) against the feature model by direct, three-valued evaluation; SAT stays in feature-check --deep"
status: proposed
tags:
  - variability
  - feature-model
  - validation
---

## Context

GH #617. ISO/IEC 26580:2021 defines a *feature constraint* as a "formal relationship between two
or more features that is necessarily satisfied for all member products" (3.6), and its
engineering process includes the task "check the selections in a bill-of-features for
consistency with all of the constraints" (8.4.5.2). A syscribe `Configuration` is a
bill-of-features (3.1). Today plain `validate` does not perform that task.

### What each command checks today (0.66.0)

| Command | Configuration-validity checks |
|---|---|
| `validate` | Resolution and shape of `features:` (`E238`, `E239`, `W016`), parameter bindings (`E203`–`E206`, `E222`, `W017`, `W027`), `parameterConstraints` (`E221`/`W025`/`E250`), inheritance (`E215`, `E234`–`E237`), staging (`E751`–`E757`), `subConfigurations:` (`E516`–`E519`, `E523`). **No** mandatory, group, cardinality, parent or `requires`/`excludes` check. |
| `validate --config <C>` / `--all-configs` | The projected variant re-validated with the ordinary validator (`projection::validate_projected`); the same per-Configuration rules as `validate`, nothing about the selection's validity. `ADR-SYS-PLE-001` says products are "certified with `validate --config` and gated across the family with `validate --all-configs`", which is not true of the bill-of-features itself. |
| `feature-check` | Adds `E212` and `E219`/`E220` (`requires`/`excludes` violated by a Configuration, `feature_model::check_feature_model`), `W011`/`W012`/`W014`/`W024`. Partial staged Configurations skip `E219` for a required feature whose window is still open. |
| `feature-check --deep` | SAT (batsat): `E223` void, `E224` dead, `W018` false-optional, `E225` a Configuration is not a model of the feature model (mandatory, group, cardinality, parent; `requires`/`excludes` excluded because they are `E219`/`E220`), `E758` a staged chain leaves no valid completion. |
| `configure <C>` | SAT; treats the Configuration as a *partial* assignment (absent = open) and reports satisfiable, forced and free features. |
| `validate` (`E518`) | For a `subConfigurations:` entry, runs `validate` plus `check_feature_model_deep` on the target. Because `E219`/`E220` are not `validate` errors and `E225` excludes them, a sub-Configuration that violates a `requires:`/`excludes:` passes `E518` today. |

`E216` (mandatory feature omitted or `false`), `E217` (both sides of an `alternative` group) and
`E218` (`or` group `cardinality:` violated) are listed in spec §9.11 as *not yet implemented*;
no code emits them and they are absent from `prompts/spec/validation.md` and
`docs/validation/rules.md`.

### What the check costs

For a *complete* selection, validity is evaluation, not search: the feature model is a
propositional formula (Batory 2005) and the "valid product" operation evaluates it under one
total assignment, linear in the size of the model; only the "valid partial configuration"
operation needs a solver (Benavides et al. 2010). The code already reflects this:
`feature_model::config_violations` evaluates the clauses under the selection without calling the
solver, except when the model has abstract features. Even that case needs no new solver call in
`validate`: abstract features' values are derived once at load (`config_inherit` →
`derive_abstract_selections`) into the effective selection that every per-Configuration rule
reads. One caveat: the encoding writes "at least *m* of *k*" as all (*k*−*m*+1)-subsets, so a
direct count is the right implementation for `validate`, not the clauses.

`group_card` reads `cardinality:` only in the `lo..hi` form; an exact `"2"` silently falls
back to the group kind's default. No model in this repository uses `cardinality:`.

### Semantics in force

- **Closed world.** `E219`/`E220`/`E225` read an absent feature as deselected. `configure`
  reads it as open. Spec §9.8/§9.10 say an absent feature "takes its default", but the model
  crate does not read `FeatureDef.defaultValue` (only the browser's feature editor does), so the
  effective default is `false`.
- **Staged Configurations** (`ADR-SYS-BT-001`). A staged Configuration that another staged
  Configuration derives from is *partial* (`staging::partial_config_names`); `E225` skips it and
  `E758` judges it instead. Projection uses a different notion: a feature is *open* at a
  Configuration's stage if its window reaches a later stage and no Configuration of the chain
  decided it (`staging::open_features`) — which also covers a *leaf* staged Configuration that
  leaves a `runtime` feature to the running system. `E225` judges such a leaf as complete.
- **Inheritance** (`derivedFrom:`, §9.8). Every per-Configuration rule reads the effective
  (inherited plus own) selection.
- **Consolidation** (`subConfigurations:`, `ADR-SYS-HPLE-001`). Each tier's Configuration
  selects from its own feature model; a lower tier knows nothing of the tier above.

### Effect on this repository

`feature-check --deep` with the 0.66.0 binary on every model that has a feature model and at least
one Configuration — `model/` (3), `model_gti/` (4), and `examples/` `doc-render` (1),
`evidence-transfer` (2), `generators/aconfig` (3), `hple-multitier` `battery-cell` (1),
`battery-pack` (1) and `vehicle` (2), `knockout` (2), `planning-item` (2), `ple-fixture` (4),
`reqif-overlay` (2), `single-file-feature-model` (2), `staged-configuration` (3),
`sysmlv2-submodel` (2) — reports no `E219`, `E220`, `E225`, `E758` or void model. `model_auto/`,
`model_mg/` and `model_sil/` have no feature model. The checks decided here would therefore raise
no new finding on these models. 115 test files under `crates/*/tests` declare a `FeatureDef`;
tests that compare `validate` output exactly may gain findings and must be reviewed during
implementation.

### Standards and tools

| Source | How a configuration is judged | Local or global |
|---|---|---|
| ISO/IEC 26580:2021 | A bill-of-features must satisfy every feature constraint (3.6); checking it is a process task (8.4.5.2). Says *what*, not *how*. | — |
| FeatureIDE | The configuration editor "checks whether the configuration is valid to the feature model" and shows validity in its header with the number of configurations that complete the current partial one; decision propagation selects or greys out implied features. | Global (SAT/BDD), interactive. |
| pure::variants | Model evaluation is "verifying that a VDM complies with the feature and family models": restrictions, then tree-structure relations (alternatives, or-groups) and element relations, then constraints. In *full* mode an unselected feature is excluded; in *partial* mode it is an open decision and the checks are three-valued, an error raised only when a check is false. Mandatory children of a selected parent are selected during traversal. Inherited selections cannot be changed in the inheriting VDM. | Local per relation/constraint; the auto resolver is a separate step. |
| Kconfig | `depends on` bounds a symbol's value from above, `select` forces a lower bound "without visiting the dependencies", a `choice` "only allows a single config entry"; the tools compute each symbol's value from these and warn on a `select` with unmet direct dependencies. | Local per symbol; no solver. |
| Czarnecki et al. 2005 | Staged configuration by specialization: each stage yields a specialised feature model; a stage is acceptable while at least one complete configuration remains. | Global. |

The tools agree on the split this ADR adopts: a cheap, local evaluation of a (possibly partial)
selection that reports only definite violations, and a separate solver-backed analysis for
"can this still be completed" and model-wide properties.

Term mapping (the glossary itself is GH #619):

| syscribe | ISO/IEC 26580 | FeatureIDE | pure::variants | Kconfig |
|---|---|---|---|---|
| feature model (`FeatureDef` tree, `FeatureModel`) | feature catalogue | feature model | feature model | Kconfig tree |
| `Configuration` | bill-of-features | configuration | variant description model (VDM) | `.config` |
| all `Configuration`s | bill-of-features portfolio | — | set of VDMs | defconfigs |
| `requires:`/`excludes:`, `parameterConstraints` | feature constraints | cross-tree constraints | relations, constraints | `depends on`, `select` |
| `mandatory:`, `groupKind`, `cardinality:` | — (structure of the catalogue) | mandatory, alternative, or | mandatory, alternative, or | `choice` |
| staged / partial Configuration | — | partial configuration | partial evaluation | — |
| `derivedFrom:` between Configurations | — | — | VDM inheritance | — |
| `validate` (this ADR) | 8.4.5.2 check | validity in the editor header | model evaluation | value computation |
| `feature-check --deep` | — | void/dead/false-optional analysis | auto resolver, analyses | — |

## Decision

1. **`validate` checks every bill-of-features.** For each `Configuration`, on its effective
   selection (inherited, own and derived abstract values), `validate` reports each violated
   structural constraint by direct evaluation, with no solver call:
   - `E216` a mandatory member is not selected while its parent is (or a mandatory top-level
     feature is not selected);
   - `E217` an `alternative` group whose node is selected has no selected child, or more than its
     upper bound (default exactly one);
   - `E218` an `or` group (or a group with an explicit `cardinality:`) whose node is selected has
     a selected-child count outside its cardinality; `cardinality:` is read as a §6 multiplicity,
     so an exact `"2"` means `2..2`;
   - a selected feature whose parent feature is not selected (code: open question 3);
   - `E219`/`E220` (`requires:`/`excludes:`), now also raised by `validate` (open question 4).

   Groups are checked by counting selected children, never through the subset clauses. Each
   finding names the Configuration, the constraint and the features involved.
2. **Three-valued for partial Configurations.** Each Configuration has an *open* set *U*; a
   feature in *U* is unknown, every other absent feature is deselected (closed world, as `E225`
   today). A constraint is reported only when it is false for every value of its unknown
   features: a mandatory child that is explicitly deselected, an `alternative` with two selected
   children, a count of selected plus unknown children below the lower bound. Which
   Configurations have a non-empty *U* is open questions 1 and 2. Whether some combination of
   unknowns still completes the selection is not checked here; that remains `E758` under
   `feature-check --deep`.
3. **Per product, with the source named.** Every Configuration is a bill-of-features and is
   judged, including one that only inherits the violating entries; the message then names the
   ancestor that decided them (open question 7).
4. **Lens.** In `validate --config <C>` the selected Configuration's findings are reported; in
   `validate --all-configs` they count in that Configuration's row and exit code.
   `feature-check` reports the same codes, as `E221` is shared today.
5. **`W016` suppresses them.** A Configuration that parsed no selection already has `W016`; it
   does not also get one `E216` per mandatory feature.
6. **`E518` unchanged in mechanism.** It already treats any `validate` error on a local or peer
   target as "not internally valid", so it picks up the new codes and `E219`/`E220` without
   change; its message names the code found.
7. **Not a guarded-write gate.** The new codes stay out of `mutate::guard::is_gating_error`, so
   switching an alternative in two edits stays possible (`REQ-TRS-MCP-008`); the delta reports
   them.
8. **Errors.** The codes are errors (`E`), as `E219`/`E220`/`E225` are (open question 1).
9. **Documentation.** Spec §9.8/§9.11, `prompts/spec/validation.md`, `docs/validation/rules.md`,
   `explain`, `help` and `docs/model-guide/variability.md` lose "not yet implemented" for these
   codes and state which command reports what.

## Consequences

- `validate` and `validate --all-configs` become a real bill-of-features gate, as
  `ADR-SYS-PLE-001` already assumes. The language server shows the findings while a Configuration
  is edited, since it runs `validate`.
- Cost is linear in features × Configurations; no solver call is added to `validate`.
- `feature-check --deep` keeps model-wide analysis (`E223`, `E224`, `W018`, `E758`) and the
  explanations; `E225` changes as open question 5 decides.
- The open set *U* becomes one shared definition (open question 2); if it is the projection's
  notion, `E219` and `E225` for staged Configurations move to it too, so all checks agree on what
  a staged Configuration leaves open.
- The `cardinality:` reading is corrected in the solver encoding as well, so `validate` and
  `--deep` never disagree on a group.
- No model in the repository gains a finding (see Context); test expectations that compare
  `validate` output exactly are reviewed.
- Requirements: `REQ-TRS-CFGVAL-000` to `REQ-TRS-CFGVAL-006`.

## Alternatives considered

- **Keep the status quo** (validity only under `feature-check --deep`). Rejected: ISO/IEC 26580
  makes the check part of producing a product, and `validate --all-configs` is the gate users run.
- **Run the SAT analysis inside `validate`.** Complete (it would also catch a partial
  Configuration with no completion), but it spends solver time on every edit and in the language
  server for what is evaluation in the complete case, and void/dead analysis is model-wide, not
  per Configuration. Rejected for `validate`; kept in `--deep`.
- **The standard tool approach: local evaluation, full or partial** (pure::variants model
  evaluation; FeatureIDE validity for a complete configuration; ISO/IEC 26580 8.4.5.2). Adopted
  as the basis of decisions 1 and 2.
- **Completing the selection instead of reporting** (Kconfig computes values from the
  dependencies; pure::variants selects mandatory children during traversal; FeatureIDE propagates
  decisions). Not adopted here: syscribe never rewrites an authored Configuration, and an implied
  selection changes projection and `appliesWhen:` results, which is its own decision. Implicit
  mandatory completion in the effective selection is open question 6.
- **Move `E225` into `validate` as the single code.** One code, no catalogue change, but the
  finding does not say which kind of constraint broke and the three codes already in the spec
  stay dead. Open question 3, option (c).

## Open questions

1. **Severity and `draft` Configurations.** A `draft` Configuration is "being assembled; feature
   selection incomplete" (§9.8).
   - (a) Errors for every Configuration, closed world for drafts too.
   - (b) Errors; a `draft` Configuration is evaluated in partial mode (every absent feature is
     open), every other status in full mode — pure::variants' partial and full evaluation.
   - (c) Warning codes for drafts and error codes otherwise (a pair per rule, as `E243`/`W245`).

   *Recommended: (b).* It keeps one code per rule, never reports a draft for what it has not yet
   decided, and still reports what it has decided wrongly (two alternatives, an explicitly
   deselected mandatory feature).
2. **Which staged Configurations are partial.**
   - (a) Only those another staged Configuration derives from (`partial_config_names`, as `E225`
     and `E219` today); a leaf staged Configuration is judged complete.
   - (b) Every staged Configuration, with *U* = `staging::open_features` (the projection's
     notion); `E219` and `E225` move to the same definition, and `E758` covers completion.
   - (c) Staged Configurations are skipped; `E758` alone judges them.

   *Recommended: (b).* A `load` Configuration that leaves a `runtime` feature to the running
   system is partial, and projection already treats it so; the checks should agree.
3. **Codes.**
   - (a) Emit the specified `E216`/`E217`/`E218` and allocate one new code (next free in the
     `E2xx` block, `E244`) for a feature selected without its parent.
   - (b) `E216`–`E218`, with the parent case reported as `E216` ("parent/mandatory membership").
   - (c) One code, `E225`, moved into `validate`.

   *Recommended: (a).* One code per rule, each with its own `explain` text; the parent case is not
   a mandatory violation.
4. **`requires:`/`excludes:` in plain `validate`.**
   - (a) Yes: `E219`/`E220` are raised by `validate` and still by `feature-check`.
   - (b) No: they stay `feature-check` only.
   - (c) Only under `validate --config`/`--all-configs`.

   *Recommended: (a).* ISO/IEC 26580 3.6 does not distinguish cross-tree constraints from the
   tree, the check is as cheap, and it closes the `E518` gap for a sub-Configuration that violates
   one.
5. **`E225` afterwards.**
   - (a) `E225` stays in `--deep`, reported only when no structural code fires for that
     Configuration (the abstract-completion clash that evaluation cannot name).
   - (b) `E225` unchanged, so `--deep` repeats what `validate` says.
   - (c) `E225` retired.

   *Recommended: (a).* No duplicate findings, and the SAT-only case keeps a code; `E518`'s
   message and `invalid_configs` keep working.
6. **An absent mandatory feature.**
   - (a) Closed world: absent under a selected parent is `E216`, as `E225` does today.
   - (b) Implied: the effective selection completes mandatory children of a selected parent (as
     abstract values are derived), so only an explicit `false` is `E216`; projection and
     `appliesWhen:` see the completed selection.
   - (c) (a) now, (b) as a separate decision together with the unread `FeatureDef.defaultValue`.

   *Recommended: (c).* (b) is what pure::variants and FeatureIDE do and ISO/IEC 26580 does not
   model common characteristics as features at all, but it changes projection results and needs
   its own requirements.
7. **A violation that a Configuration only inherits.**
   - (a) Reported on every Configuration whose effective selection violates it, naming the
     ancestor that decided the entries.
   - (b) Reported only on the earliest Configuration of the `derivedFrom:` chain (as `E758`).

   *Recommended: (a).* Each Configuration is a product that ships; (b) would let `validate --config`
   on a derived product pass while it is invalid.

## Sources

- ISO/IEC 26580:2021, *Methods and tools for the feature-based approach to software and systems
  product line engineering*, 3.1, 3.5, 3.6, 7.3, 7.4, 8.4.5.2 —
  https://www.iso.org/standard/43139.html (terms from the iTeh preview sample).
- FeatureIDE wiki, *Configuration Editor* — https://github.com/FeatureIDE/FeatureIDE/wiki/Configuration-Editor
- pure::variants User's Guide, 5.8 *Variant Description Evaluation* and 5.7 *Inheritance of
  Variant Descriptions* —
  https://www.pure-systems.com/pv-update/additions/doc/latest/com.ps.consul.eclipse.ui.doc/ch05s08.html
- Linux kernel, *Kconfig Language* — https://docs.kernel.org/kbuild/kconfig-language.html ;
  unmet-direct-dependency warning, C. Marinas, kbuild patch 2009 —
  https://lore.kernel.org/r/20090812112308.30683.24700.stgit@pc1117.cambridge.arm.com
- D. Batory, "Feature Models, Grammars, and Propositional Formulas", SPLC 2005.
- D. Benavides, S. Segura, A. Ruiz-Cortés, "Automated analysis of feature models 20 years later:
  A literature review", *Information Systems* 35(6), 2010 ("valid product", "valid partial
  configuration").
- K. Czarnecki, S. Helsen, U. Eisenecker, "Staged configuration through specialization and
  multilevel configuration of feature models", *Software Process: Improvement and Practice*
  10(2), 2005.
