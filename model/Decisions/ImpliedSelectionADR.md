---
type: ADR
id: ADR-SYS-CFGVAL-002
name: "One effective selection per Configuration: unnamed ancestors and mandatory members follow the feature tree everywhere; FeatureDef defaultValue is retired"
status: proposed
tags:
  - variability
  - feature-model
  - validation
  - projection
---

## Context

GH #623, split from GH #617 (`ADR-SYS-CFGVAL-001`, owner decision 6 and its addendum). Two
questions were left open there:

1. Should a mandatory child of a selected parent be selected implicitly, as pure::variants and
   FeatureIDE do, instead of `E216` when the Configuration does not name it?
2. Spec §9.6 documents `FeatureDef.defaultValue` ("default selection state when not explicitly
   bound in a `Configuration`") and §9.10 says an absent feature "takes its `FeatureDef`
   default". What does an absent feature mean, and should every command read it the same way?

Investigating the second question found that the answer to the first is already given in half of
the code base and denied in the other half, and that the `ADR-SYS-CFGVAL-001` addendum (an
unnamed ancestor of a selected feature is selected, GH #228) is honoured by the validity checks
but not by projection.

### `defaultValue` is documented but not part of the format

- The only mentions are spec §9.6 (schema table row), §9.8 (`features:` row: "its `defaultValue`
  is not applied", added by GH #617) and §9.10 *Evaluation* ("a feature absent from `features:`
  takes its `FeatureDef` default").
- `RawFrontmatter` has no such field: `defaultValue:` on a per-file `FeatureDef` or on a
  `featureTree:` entry raises `W047` (unrecognized frontmatter field) with the 0.66.0 binary.
- It is absent from `syscribe template FeatureDef`, `syscribe help FeatureDef`,
  `prompts/spec/fields.md`, `prompts/create-model.md` and `docs/model-guide/variability.md`.
- No model, example, `qual/` fixture or test in this repository sets it. (`ADR-SYS-CFGVAL-001`
  says the browser's feature editor reads it; it does not. The editor's `defaultValue` is the form
  field for a *parameter's* `default:`, `feature-core.ts`.)

So `defaultValue` exists only as prose. The effective default of an unnamed feature is `false`
in every command that closes the world, and "open" in the ones that do not.

### How each command reads a feature a Configuration does not name (0.66.0)

"Ancestor" means a feature above a selected one; "mandatory" means a `mandatory: true` member of a
selected parent (or a mandatory top-level feature). Measured on a scratch model (below) unless a
source file is cited.

| Command / check | Unnamed ancestor of a selected feature | Unnamed mandatory member | Other unnamed feature |
|---|---|---|---|
| `validate` `E216`–`E220`/`E244` (`configuration_validity_findings`) | selected (GH #228) | **not selected** → `E216` | deselected; open for `draft`/staged (`REQ-TRS-CFGVAL-004`) |
| `feature-check --deep` `E225` | selected | not selected (reported as `E216`) | deselected; same open set |
| `feature-check --deep` `E758` | — (SAT completion) | — (SAT completion) | open for staged chains |
| `configure <C>` text (forced/free) | **forced true** | **forced true** | **open** (free), even for an `approved` Configuration |
| `configure <C> --json` `provenance.selections` | selected, source `implied` | selected, source `mandatory` | not listed |
| `show <C>` | not listed | not listed | not listed |
| `E203` (binding a parameter of an unselected feature) | selected | **selected** (`feature_states`, GH #606) | deselected / undecided |
| `W017` (required parameter unbound) | not selected | **not selected** (no `W017`) | not selected |
| `params export`, `residual`, generator `variability` (`resolved_variability::feature_states`) | selected | selected (follows parent) | deselected / undecided |
| projection `--config` (`list`, `validate --config`, `why-active`, `trace`, …) | **deselected** | **deselected** | deselected; open only for staged (`open_features`) |
| `matrix`, `matrix --features` | deselected | deselected | deselected |
| `build-config` (`buildExports`, `buildVar`) | **deselected** (`whenDeselected` emitted) | deselected | deselected |
| `E519` (cross-tier binding; owning tier's selection) | deselected | deselected | deselected or undecided |
| staged projection, mandatory child of an *undecided* parent | — | **deselected** (element dropped) | — |

Concrete evidence (scratch model: `Brakes` mandatory top-level with a required parameter, `Nav`
optional with mandatory child `Gps` and optional child `Map`, one `PartDef` gated on each):

- `CONF-SCR-LEAF` (approved) names `Brakes`, `Nav::Gps`, `Nav::Map` only. `validate` reports
  **0 errors** (Nav implied by GH #228); `configure --json` lists `Nav` as selected, source
  `implied`. Yet `list PartDef --config CONF-SCR-LEAF` drops `NavBox`, `why-active NavBox`
  says `Features::Nav = false … inactive`, `matrix --features` leaves `Nav` blank and
  `build-config` exports `ENABLE_NAV=0`. A Configuration that validate accepts is projected and
  built as a different product. This is a live defect of the `ADR-SYS-CFGVAL-001` addendum,
  independent of how question 1 is answered, and the authoring prompt already teaches the
  pattern (`prompts/create-model.md`: "Platform itself is implied").
- `CONF-SCR-NAV` (approved) names only `Nav`. `validate`: `E216` for `Brakes` and for `Gps`.
  `configure`: satisfiable, forced true `Brakes`, `Nav::Gps`. It also binds
  `Brakes.maxBar` with no `E203`, because `E203` already treats the unnamed mandatory `Brakes`
  as selected: the same file is told `Brakes` is selected and that it is not.
- `CONF-SCR-DRAFT` (draft) names only `Nav`: no `E216` (partial mode), but projection drops
  `BrakeCtl` and `GpsRx` and `build-config --no-validate` exports `ENABLE_BRAKES=0`.
- Staged: with `Nav` bound `compile..load`, `CONF-SCR-BUILD` (`compile`) leaves `Nav` undecided.
  Projection retains `NavBox` (variant-retained) but drops `GpsRx`, while `feature_states` says
  the mandatory `Gps` follows its parent and is undecided.
- `Radio` with `defaultValue: true` is `W047`, `free` in `configure`, deselected everywhere else.

Two further defects surfaced and are outside this decision: (a) `validate --config <C>` keeps
every stored Configuration whose selection equals `C`'s (`projection::validate_projected`,
GH #245), so a twin's validity findings are counted in `C`'s row of `--all-configs` (the draft
`CONF-SCR-DRAFT` row shows `CONF-SCR-NAV`'s two `E216`); (b) `build-config --config <C>` refuses
when *another* Configuration has a validity error.

### Effect on the models in this repository

`configure --json` over all 34 Configurations of `model/`, `model_gti/` and every example with a
feature model lists **no** selection with source `implied` or `mandatory`: every Configuration
names every ancestor and every mandatory member it needs (as `E216` now forces for non-draft
ones). Computing implied selections everywhere therefore changes no projection, matrix,
`build-config`, `params export` projection-hash or finding on these models. Test fixtures under
`crates/*/tests` that rely on an unnamed mandatory feature being deselected must be reviewed during
implementation.

### Standards and tools

| Source | Unnamed mandatory member | Unnamed ancestor | Default selection |
|---|---|---|---|
| ISO/IEC 26580:2021 | The bill-of-features is "the set of feature selections" for one member product (3.1) and is checked against every feature constraint (8.4.5.2). It does not say whether implied selections are written or derived. | same | not defined |
| pure::variants (5.8 *Variant Description Evaluation*) | "If a parent element is selected, any unselected mandatory child element will also be selected." | "a selected element always requires a selected parent element" — the parent is selected by propagation. | A feature may be *default selected*: selected when its parent is, unless its restrictions are all false; "In partial configuration mode, the default-selection state is not relevant." Unselected = excluded in full mode, open in partial mode. |
| FeatureIDE (Configuration Editor) | Decision propagation (SAT) sets implied features *automatically*; they are shown with a box and cannot be deselected while the implying choice stands. The configuration file records `manual` and `automatic` state per feature separately (e.g. `automatic="selected" manual="undefined"` for the root). | same (propagation) | none for features (attribute default values only, in extended models) |
| Kconfig | No mandatory relation; `select` forces a lower bound and `imply` a weaker one. | `depends on` bounds from above (no upward implication). | `default` "is only assigned to the config symbol if no other value was set by the user"; `make olddefconfig` fills symbols missing from `.config` with their defaults and `savedefconfig` stores only non-default values. |

The feature-model tools (pure::variants, FeatureIDE) derive what the tree implies and keep the
user's decisions apart from it; neither treats an omitted mandatory member as an error. A
default selection exists in pure::variants (full mode only) and Kconfig, where configurations are
deliberately minimal and defaults carry product content.

## Decision

1. **One effective selection.** Each `Configuration`'s *effective selection* is its authored
   selection (own, inherited through `derivedFrom:`, derived abstract values) closed under the
   feature tree, to a fixpoint:
   - an ancestor the selection does not name, of a selected feature, is selected (GH #228, the
     `ADR-SYS-CFGVAL-001` addendum);
   - a `mandatory` member the selection does not name takes its parent's state — selected under a
     selected parent, deselected under a deselected one, open under an open (undecided) one — and
     a mandatory top-level feature is selected;
   - an explicit entry (`true` or `false`, own or inherited) is never changed by the closure.

   The rules are exactly those of `resolved_variability::feature_states` (GH #606), which becomes
   the single definition for unstaged Configurations as well. The authored file is never
   rewritten (open question 1).
2. **Everything reads it.** Projection and `appliesWhen:` evaluation (`--config`, `why-active`,
   `trace`, `list`, `export`, …), `matrix`, `build-config`, `show`, `configure`, `E203`, `W017`,
   `E519`/`E523`/`W513`, `W011`/`W012`, the validity checks (`E216`–`E220`, `E244`) and
   `feature-check --deep` (`E225`, `E758`) read the effective selection, with the open set of
   `REQ-TRS-CFGVAL-004` applied after the closure. In particular the implied-ancestor rule already
   decided by `ADR-SYS-CFGVAL-001` reaches projection and `build-config` (the `CONF-SCR-LEAF`
   defect is fixed whatever is decided on mandatory members).
3. **`E216` narrows.** `E216` is raised for a mandatory member that is *explicitly* `false` (own or
   inherited) while its parent is selected, and for a mandatory top-level feature explicitly
   `false`. An unnamed mandatory member is no longer an error. `E244` is unchanged (explicit
   `false` ancestor only).
4. **Staged and draft.** The closure runs before the open set is applied: a mandatory member of an
   open parent is open (and an element gated on it is variant-retained, not dropped); a mandatory
   member of a selected parent is selected even in a `draft` Configuration, since it is not a
   choice.
5. **Provenance shown.** Every consumer that lists selections distinguishes the source: `own`,
   `inherited` (with the ancestor), `abstract`, `implied` (with the child) and `mandatory` — as
   `configure --json` does today. `show <Configuration>` lists implied features under *Feature
   selections* with their source; `matrix --features` marks them apart from authored ones (open
   question 4).
6. **`configure` agrees with `validate`.** `configure <C>` applies the same open set as the
   validity checks: for a complete Configuration an absent, non-implied feature is deselected, so
   `satisfiable` means "valid"; forced/free are reported over the open features only. An explicit
   option asks for the assistance reading (every absent feature open) (open question 3). The
   browser configurator (`configure_selection`) is interactive and stays open-world.
7. **`defaultValue` is retired.** It is removed from spec §9.6 and §9.10; §9.10 says an absent
   feature takes the value of the effective selection. `defaultValue:` on a `FeatureDef` or a
   `featureTree:` entry keeps raising `W047`, with a message naming the replacements (`mandatory:
   true`, or an explicit entry in each Configuration, or a shared `derivedFrom:` base) (open
   question 2).
8. **`W016` unchanged.** A Configuration with no selection is not closed (no mandatory top-level
   feature is selected for it) and gets no validity findings.
9. **Contract outputs.** `params export` and the generator `variability` object already read
   `feature_states`, so their projection-hash does not change. The `--json` outputs that list
   selections gain the `source` kinds above; no existing key changes meaning.

## Consequences

- A Configuration accepted by `validate` is projected, matrixed and built as the same product.
- A Configuration names only its choices; mandatory members and ancestors follow the tree, as in
  pure::variants and FeatureIDE. Smaller files, no `E216` noise when a feature becomes mandatory.
- The price: making a feature `mandatory: true` (or moving it under a selected parent) changes
  every product that does not name it, without a change to any Configuration file. It is a
  feature-model change, reviewed as one; a `Baseline` with `frozenScope.config` detects the
  changed projection as drift, and `show`/`matrix` name the feature as `mandatory`.
- `E203` and `W017` stop disagreeing: a required parameter of an unnamed mandatory feature is
  `W017` when unbound, and binding it is no longer contradicted by `E216`.
- The staged projection keeps elements gated on a mandatory member of an undecided feature.
- `configure` on a complete Configuration reports its validity, not a reading as a partial
  assignment; scripts that relied on `free` features of an approved Configuration need the new
  option.
- Spec §9.6/§9.8/§9.10/§9.11, `prompts/spec/validation.md` (`E216`), `docs/validation/rules.md`,
  `docs/model-guide/variability.md`, `prompts/create-model.md`, `explain E216` and
  `help Configuration` are updated; `ADR-SYS-CFGVAL-001` gets a pointer addendum to this ADR.
- No model in the repository changes output (see Context). Requirements: `REQ-TRS-CFGVAL-007`
  to `REQ-TRS-CFGVAL-011`.

## Alternatives considered

- **Explicit only (status quo, `E216` for any unnamed mandatory member).** Every product is
  spelled out in one file, and a feature made mandatory forces a review of every Configuration.
  Rejected as the recommendation because the code base does not hold it today (`E203`,
  `feature_states`, `params export`, `configure` already treat the member as selected) and
  because the implied-ancestor rule already chose derivation over spelling-out for the same
  tree. Kept as open question 1, option (b); even then decision 2 must still apply the implied
  ancestors to projection and `build-config`.
- **Implicit selection written back into the file** (a `configure --write` that adds the implied
  entries). Makes files self-describing, but every feature-model edit then needs a rewrite of
  every Configuration, and an agent edit could silently change products. Rejected; FeatureIDE's
  separate `automatic` state is the derived view this ADR keeps in memory and in provenance.
- **Honour `defaultValue`** (pure::variants default-selected; Kconfig `default`). Moves product
  content from the Configuration into the feature model, invisible in the bill-of-features and in
  a Configuration's content hash; only meaningful in full mode, so it would add a fourth notion of
  "absent". No model uses it and the parser has never accepted it. Rejected (open question 2).
- **Honour `defaultValue` only as a seed for interactive configuration** (the browser configurator
  and `configure` suggestions). Harmless to products, but adds a field for a UI convenience.
  Open question 2, option (c).
- **Close the world only in `validate` and leave projection explicit.** This is today's state and
  produces the `CONF-SCR-LEAF` defect. Rejected.

## Open questions

1. **Unnamed mandatory member of a selected parent.**
   (a) **Selected implicitly in the effective selection everywhere; `E216` only for an explicit
   `false` (recommended).**
   (b) Explicit only: keep `E216` for an unnamed one, and make `E203`, `feature_states`,
   `params export` and `configure` provenance treat it as not selected (they change instead).
   (c) Selected implicitly, plus an advisory `I`-code per implied mandatory feature so a
   reviewer sees the derivation in `validate` output.
   (d) Implicit only in `draft` and staged Configurations; `E216` for a complete one.
2. **`defaultValue`.**
   (a) **Retire it: remove it from the spec; `W047` with a message naming the replacements
   (recommended).**
   (b) Honour it in full mode (non-draft, unstaged): an unnamed optional feature with
   `defaultValue: true` under a selected parent is selected (pure::variants semantics);
   requires parsing it and a `default` provenance source.
   (c) Accept it only as a suggestion for interactive configuration (browser configurator,
   `configure` hints); no effect on projection or validity.
   (d) A dedicated code (`E`/`W`) for `defaultValue:` instead of the generic `W047`.
3. **`configure <C>` on a complete Configuration.**
   (a) **Same open set as `validate`, with an option (`--open`) for the "absent = open"
   assistance reading (recommended).**
   (b) Keep "absent = open" and document that `configure` answers "can this be completed", not
   "is this valid".
   (c) Same open set as `validate`, no option.
4. **Showing implied features.**
   (a) **`show` and `--json` give the source; `matrix --features` marks an implied selection
   `(✓)` with a legend entry (recommended).**
   (b) `show`/`--json` only; `matrix` shows `✓` without distinction.
   (c) Not shown outside `configure --json`.
5. **Redundant explicit entries** (`true` on a mandatory member of a selected parent, or on an
   ancestor of a selected feature).
   (a) **Silent; they stay valid and keep a file self-describing (recommended).**
   (b) Advisory finding in `lint-docs` only.
6. **Scope of the two defects found** (the `--config` lens counting a twin Configuration's
   findings; `build-config` refusing because of another Configuration).
   (a) **Separate issues, not part of this ADR (recommended).**
   (b) Fixed under this ADR's requirements.

## Sources

- ISO/IEC 26580:2021, *Methods and tools for the feature-based approach to software and systems
  product line engineering*, 3.1, 3.6, 8.4.5.2 — https://www.iso.org/standard/43139.html
- pure::variants User's Guide, 5.8 *Variant Description Evaluation* —
  https://www.pure-systems.com/pv-update/additions/doc/latest/com.ps.consul.eclipse.ui.doc/ch05s08.html
- FeatureIDE wiki, *Configuration Editor* (manual vs automatic selection, validity, decision
  propagation) — https://github.com/FeatureIDE/FeatureIDE/wiki/Configuration-Editor ;
  *Configuration Map* (core and false-optional features) —
  https://github.com/FeatureIDE/FeatureIDE/wiki/Configuration-Map ; FeatureIDE configuration XML
  (`automatic`/`manual` attributes), feature-php `XmlConfiguration` —
  https://ekuiter.github.io/feature-php/classes/FeaturePhp.Model.XmlConfiguration.html
- Linux kernel, *Kconfig Language* (`default`, `select`, `imply`) —
  https://docs.kernel.org/kbuild/kconfig-language.html ; *Kconfig make config*
  (`olddefconfig`, `savedefconfig`) — https://docs.kernel.org/kbuild/kconfig.html
- K. Czarnecki, S. Helsen, U. Eisenecker, "Staged configuration through specialization and
  multilevel configuration of feature models", *Software Process: Improvement and Practice*
  10(2), 2005.
