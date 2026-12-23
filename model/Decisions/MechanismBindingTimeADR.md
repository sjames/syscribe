---
type: ADR
id: ADR-SYS-BT-003
name: "The realisation mechanism bounds binding time: a latest stage on the consuming design element (realisedAt:), derived for build variables, checked against the windows of what it consumes"
status: proposed
tags:
  - variability
  - binding-time
---

## Context

GH #616, follow-up of GH #612 (`ADR-SYS-BT-002` question 4 and decision 5), owner decision of
2026-12-22 after a PLE standards review.

`ADR-SYS-BT-001` gives a binding window (`bindingTime:`..`latestBindingTime:`) to a `FeatureDef` and
to each of its parameters: the stages at which the product line *allows* the decision. Nothing
records the stages at which the asset that *uses* the decision can still take it. An `#ifdef`, a
build variable, a configuration file read at start-up and a runtime flag each fix the latest stage
at which their asset can accept a decision. A feature that may be decided at `load` is useless to
code that is compiled in or out. `ADR-SYS-BT-002` decision 1 keeps a `features:` entry free of
binding-time fields, and decision 5 says that a consumer bound, if one is needed, is checked like
`E229` and is not a window of its own.

### How the model consumes a decision today

| Edge | Where it is written | What it consumes | Window known today |
|---|---|---|---|
| Presence gate | `appliesWhen:` on any element, on a package `_index.md` (inherited) and on a `features:` entry | the features the effective gate names | the features' windows |
| Value placeholder | `{{Features::F.p}}` in a body, an entry `value:`/`default:`, a typed field, a machine guard or a step | a parameter | the parameter's window |
| Declared reader | `consumedBy:` on a parameter (`REQ-TRS-BT-027`), an element or a source path | a parameter | the parameter's window |
| Build variable | `buildExports:` on a `FeatureDef` / `featureTree:` entry, `buildVar:` on a parameter or a `CalculationDef` (§9.10a) | a feature selection, a parameter value, a calculation's inputs | the windows; the mechanism is the build by definition |
| Generator | `generate <alias> --config` (`ADR-SYS-GEN-002`) | the whole resolved contract, with `open` per item | the windows and `open` |
| Code | `implementedBy:` on a `Part`/`PartDef`/`Interface`/`InterfaceDef` (§12.8); `[traceCode]` units (§12.8.1) | nothing directly: the code is reached through the element that names it | none |

The design element is the node that carries the consumption edges. `implementedBy:` entries and
`[traceCode]` units carry none: an entry does not say which feature it reads, and a code unit is
traced to an element, not to a feature.

### What goes wrong today

Checked on main at 8e4275ab (binary 0.67.0-dev) with a scratch copy of
`examples/staged-configuration` (BUILD `compile`, DEPLOY `load`, FLIGHT `runtime`), adding
`buildVar: MOTOR_KV` to `Propulsion.motorKV` (`compile..load`), `buildVar: MAX_CURRENT_A` to
`Propulsion.maxCurrentA` (`load..runtime`, default 40) and `buildExports: ENABLE_TELEM` (with
`whenDeselected: 0`) to `Telemetry` (`load..runtime`):

1. `validate` reports `0 errors, 0 warnings`. A build variable on a parameter whose window opens at
   `load`, and on a feature whose window opens at `load`, is accepted.
2. `build-config --config CONF-UAV-BUILD-001` emits `ENABLE_TELEM=0` and `MAX_CURRENT_A=40`.
   `Telemetry` is undecided at `compile`, but `build-config` reads only the Configuration's own
   selection (`build_config::resolve`), so an undecided feature is written as deselected. The default
   of an open parameter is written as if it were the value. `MOTOR_KV` is omitted.
3. `build-config --config CONF-UAV-DEPLOY-001` emits `MOTOR_KV=1000` and `MAX_CURRENT_A=45`, values a
   `load` stage decided. A build that ran at `compile` cannot have them.

The same defect has no check at all for a design element: a `PartDef` gated by `Telemetry`
(`load..runtime`) whose `implementedBy:` code is conditionally compiled can be modelled, and
nothing says that the product line lets the decision be taken after the code is built.

### Standards and tools

The owner's requirement: variability work is checked against ISO/IEC 26580/26550/26557/26558,
pure::variants, Gears, FeatureIDE and Kconfig, and divergences are justified.

| Source | Where binding time lives | How the mechanism fixes the stage | Syscribe position |
|---|---|---|---|
| Svahnberg, van Gurp, Bosch 2005, *A taxonomy of variability realization techniques* (Software: Practice and Experience 35(8)) | On the **realisation technique**: each technique is characterised by its introduction time and its binding time | e.g. condition on a constant binds at compilation, linker directives at linking, condition on a variable and run-time variant components at run time | Adopted: the stage is on the realisation (the consuming element). Divergence: no technique catalogue, only the stage; a technique label is question 5 |
| Kang et al., FODA (1990) and FORM (1998); Lee and Kang 2004, feature binding analysis | On the **feature** (compile, load, run time), then a technique is selected that fits it | The mapping from binding time to technique is a design guideline, not checked | Kept: the feature window (`ADR-SYS-BT-001`) stays the product-line statement. Added: the check FORM leaves to the designer |
| ISO/IEC 26550:2015 (reference model) | Domain realisation builds variability into assets; application realisation binds it | The asset carries the mechanism | Adopted: the design element and its code are the asset |
| ISO/IEC 26557:2016 (variability mechanisms) | Binding time is the moment of variability resolution, chosen independently of variability modelling (3.4); variability mechanisms realise variability in assets | The mechanism determines when its asset can be resolved | Adopted: the mechanism bound is a property of the consumer, independent of the feature window, and the two are checked against each other |
| ISO/IEC 26558:2017 (variability modelling) | In the variability model, traced to the assets that realise each variation point | The trace links model to asset | Kept: windows stay in the feature model; `appliesWhen:`, placeholders and `consumedBy:` are the traces the check walks |
| ISO/IEC 26580:2021 (feature-based PLE) | Variation points in shared assets are expressed over features and actuated by the configurator from a bill-of-features, possibly in several stages | The variation point's kind fixes what it can actuate | Adopted: the consuming element plays the variation point. Divergence: Syscribe has no configurator that actuates assets; it checks the stage instead |
| pure::variants | Not in the feature model. The family model's source elements (a file, a fragment, a flag file that becomes a `#define` header, a makefile variable, conditional text) and the transformation that processes them fix it | Derived from the source element type | Adopted: a build variable is derived as build-stage, like a flag file or makefile variable. Divergence: no family model; `implementedBy:` plus `realisedAt:` plays its part |
| BigLever Gears | Not in the feature profile. Variation points in assets hold logic over features; the product configurator actuates them, in stages for multistage configuration | Derived from what the variation point emits (an asset variant at build, a runtime configuration file) | Adopted as for pure::variants |
| FeatureIDE | Not in the feature model. The project's composer fixes it: preprocessors (Antenna, Munge, CPP), feature-oriented composition and AspectJ at generation or compile time; the runtime-variability composer reads a properties file at run time | One composer per project | Adopted: the mechanism decides. Divergence: per element, since one Syscribe model spans several mechanisms |
| Kconfig / Kbuild | Implied by how a symbol is used, not declared. `#ifdef CONFIG_X` / `IS_ENABLED()` through the generated `autoconf.h` and `obj-$(CONFIG_X)` in Makefiles are build time; a tristate `m` is a loadable module (load); run-time tuning through module parameters, sysfs and sysctl is outside Kconfig | Derived from the mechanism | Adopted: `buildExports:`/`buildVar:` are the Kconfig equivalent (`build-config --format kconfig`) and get a derived build stage. Divergence: Syscribe states a window on the feature where Kconfig states none |
| SysML v2 | No binding time. Nearest concept: the feature-value kind (`valueKind:`, §3.6.1) | — | Extension, as in `ADR-SYS-BT-001` |

Every tool that carries binding time on the mechanism side derives it from the mechanism's kind or
from where the mechanism lives. None puts it on a feature-usage entry, which agrees with
`ADR-SYS-BT-002` decision 1.

## Decision

1. **The bound lives on the consumer, not on the feature model.** `FeatureDef` and parameter windows
   are unchanged and remain the product-line statement of when a decision may be taken. A
   `features:` entry, an inline connection, an `Attribute` and an `AttributeDef` stay free of
   binding-time fields (`ADR-SYS-BT-002` decision 1). The consumer states only the latest stage at
   which it can accept a decision. That stage is not a window and decides nothing.

2. **`realisedAt: <stage>` on a design element.** An optional scalar naming a stage of the effective
   vocabulary (`ADR-SYS-BT-001` rule 2): the latest stage at which the element's realisation, the
   element and every artefact its `implementedBy:` names, can accept a decision it consumes.

   | Field | Type | Default | Allowed on |
   |---|---|---|---|
   | `realisedAt` | stage name (string) | absent: unchecked | the SysML definition and usage kinds (architecture and behaviour); question 2 |

   - An unknown stage is `E230`, whose text widens to name `realisedAt:`. Absent means unspecified,
     which opts the element out of every check here, as an absent window does.
   - On a native process type (`Requirement`, `TestCase`, `TestPlan`, `ADR`, `PlanningItem`,
     `Configuration`, `FeatureDef`) or on a `features:` entry it is `W047`, with a hint that names
     the element that realises the decision.
   - `realisedAt: runtime` never conflicts: nothing is decided later than `runtime`. It documents the
     mechanism (a runtime flag).
   - One element, one mechanism. An element whose artefacts use mechanisms of different stages is
     split into the parts that realise them, or takes the earliest stage (question 3).

3. **The edges that are checked.** For an element `X` with a mechanism stage `L`, `X` consumes:
   - every feature its **effective gate** names (own `appliesWhen:` conjoined with enclosing
     packages', `ADR-SYS-VARVAL-001` rule 2), and every feature that gates one of its entries;
   - every parameter a **placeholder** in `X` reads (body, entries, typed fields, tagged values,
     machine guards and steps), followed through `drives:`/`bindTo:` to its source as the contract
     does;
   - every parameter whose **`consumedBy:`** names `X`, or names a path that `X`'s `implementedBy:`
     names or contains (the `owners` lookup).

4. **Derived stage for build variables.** The build consumes `buildExports:` and `buildVar:` by
   definition, so they need no field. Their mechanism stage is the **build stage**,
   `[variability] build_stage` in `.syscribe.toml` (default `compile`; a name the vocabulary lacks is
   `W757` and the default applies). The edges:
   - a `FeatureDef` (or `featureTree:` entry) with `buildExports:` consumes its own selection;
   - a parameter with `buildVar:` consumes its own value;
   - a `CalculationDef` with `buildVar:` consumes every parameter its body reads.

   A generator is not given a derived stage: the request already carries `open` per item, and the
   generator decides what it writes (question 4).

5. **Declaration check, `E765`.** Like `E229`, checked only when both ends state a stage: a
   consumer's stage `L` is earlier than the earliest stage of the window of an item it consumes,
   so no product can decide the item while the consumer can still accept it. For a gate, only a
   feature the gate needs in every product is checked: a feature in a top-level conjunct, as a
   literal or negated (`F`, `F and G`, `not F`). Under `or` the window of the gate depends on the
   product (`ADR-SYS-BT-002` decision 2), so a gate with `or` is left to `E766`. Reported on the
   consumer's file, or on the `FeatureDef` for a derived build stage; the message names the
   mechanism, the item, its window and `L`.

6. **Per-Configuration check, `E766`.** In a staged `Configuration` `C` at stage `S`, for a consumer
   that is not `absent` in `C`, an item it consumes that is not decided by stage `L` while `S` is no
   earlier than `L`:
   - a parameter whose value no Configuration of the chain at a stage no later than `L` decided
     (bound, fixed, derived from decided items, or taken through `drives:`): it is open at `L`, and
     the consumer bakes in a default or nothing;
   - a gate that is `undecided` when evaluated three-valued with every feature not decided by stage
     `L` unknown (`StageContext::open_features_at` with the view `L`).

   Reported on the earliest Configuration of a `derivedFrom:` chain that reaches `L`, as `E758` is,
   naming the consumer and the item. An item already `E765` for that consumer is not repeated.
   Unstaged Configurations close nothing, so `E766` is silent for them, as `E752` is.

7. **`build-config` follows the stage.** `build-config --config C` refuses a Configuration with an
   `E765`/`E766` on a build variable, as it refuses one with `E050`. For a Configuration earlier
   than the build stage, a build variable whose item is still open is reported and the variable
   is not emitted; `--allow-open` emits it marked as open, as `params export --allow-open` does.
   An undecided feature is no longer written with its `whenDeselected:` value.

8. **Readers.** All additive:
   - `show <Elem>` prints `realisedAt` (or the derived build stage on a `FeatureDef`) and each
     consumed item with its window; with `--config`, an item `E766` would report is marked.
     `--json` gains an optional `realisation` object: `{stage, derived, consumes: [{item, kind,
     window, decidedAt, late}]}`.
   - `feature <F>` lists consumers with their stage (`rateHz: Design::Drone [runtime]`).
   - The generator request: question 4.

9. **No relaxation by Configuration.** A Configuration cannot waive `E766`. The remedy is to decide
   the item by stage `L` (bind or select it in a Configuration at a stage no later than `L`,
   or narrow its window in the feature model) or to change the mechanism (a later `realisedAt:`,
   dropping the `buildVar:`).

10. **Additive.** No existing element declares `realisedAt:`. The only behaviour change for an
    existing model is the derived build stage of decision 4, and only where a windowed item carries
    a build variable (Consequences).

## Consequences

**Survey of existing models.** Counted from frontmatter, not prose:

| Model | Windows | Staged Configurations | Build variables | `consumedBy:` | Change under this ADR |
|---|---|---|---|---|---|
| `model/` | none | none | none | none | none |
| `model_gti/` | 14 parameters at `load` (13 of `GridProfile`, read through placeholders in the `GridMonitor` and `Supervisor` state machines; `Mppt` `scanPeriodS`) | none | none | none | none. The two machines are the natural first users (`realisedAt: load`: grid settings are read at start-up), and that would be clean |
| `model_auto/` | none | none | none | none | none |
| `examples/staged-configuration`, `examples/generators/aconfig`, `examples/ple-fixture` | yes | yes | none | none | none |
| `examples/knockout` | none on `Grid.maxPowerW` | none | `buildVar: MAX_POWER_W` | none | none: an unspecified window opts out |
| `examples/single-file-feature-model` | `Wdt.timeoutMs` `bindingTime: load` | none | `buildVar: WDT_TIMEOUT_MS` on that parameter | none | **`E765`**: a build variable cannot take a value decided at `load`. The example is fixed with the implementation, by `bindingTime: compile` (it is a build variable) or by dropping the `buildVar:` |

- `validate` gains `E765`/`E766` and, if question 1 is answered (b), `W758`. `E230`, `W047` and `W757`
  widen their text. All are registered in `prompts/spec/validation.md` and
  `docs/validation/rules.md` at implementation.
- `build-config` output changes for staged Configurations: an undecided feature's
  `whenDeselected:` and an open parameter's default are no longer written as decisions (decision 7).
  No example has a staged Configuration with a build variable, so no published output changes.
- The checks reuse what exists: windows (`BindingWindow`), the effective gate, the placeholder index,
  the decision stage in the resolved contract (`resolved_variability::resolve`) and
  `open_features_at`. The new data is one field and one config key.
- A consumer's stage is per element, not per product. A Kconfig tristate built as `y` in one product
  and `m` in another has two realisations; Syscribe models them as two elements or takes the earlier
  stage. This is coarser than Kconfig and is accepted for a model at design level.
- Out of scope: checking that the code under `implementedBy:` really uses the mechanism its element
  states (no source analysis), and the out-of-scope items of `REQ-TRS-BT-000` (per-consumer parameter
  files, binder roles).
- No code is written under this ADR until it is accepted. Requirements `REQ-TRS-BT-045..049` are
  drafts.

## Alternatives considered

- **`latestBindingTime:` (or a window) on a `features:` entry.** Rejected by `ADR-SYS-BT-002`
  decision 1. An entry is not where a mechanism lives; the element is.
- **A map form of `implementedBy:` (`{path, realisedAt}`).** It is the most precise place for the
  artefact's mechanism, but an entry carries no consumption edge, so the stage would be checked
  through the element anyway. It also changes the type of a field read by `owners`, `trace-code`,
  suspect baselines (`path#symbol` keys) and `W023`. Kept as question 3 for an element whose
  artefacts genuinely differ.
- **Stage metadata on `[traceCode]` units.** Configuration, not model: not versioned with the design,
  invisible to a model without `[traceCode]`, and a unit has no edge to a feature. Rejected.
- **Producer-side: a `consumedBy:` map form with the consumer's stage on the parameter.** This puts
  the mechanism back into the feature model, against every tool surveyed and against the issue.
  Rejected.
- **Derive every stage from a mechanism kind** (`mechanism: ifdef | buildVar | loadConfig |
  runtimeFlag`, mapped to stages in `.syscribe.toml`). It reads like Svahnberg's taxonomy, but a
  closed list of kinds does not fit every platform, and the stage is the only thing the check needs.
  Derived only where the format already names the mechanism (build variables). A free label is
  question 5.
- **Warn instead of erring on the derived build stage.** A build variable that takes a `load` value
  is a contradiction that no stage can repair, like `E229`. An error.

## Open questions

1. **Partial overlap without a staged Configuration.** A consumer at `compile` reads an item whose
   window is `compile..load`. No product has decided it late yet, but the product line allows it.
   - (a) Silent in `validate`; `show` marks it; `E766` catches a staged Configuration that decides
     it late.
   - **(b) Recommended:** `W758`, a warning on the consumer, dormant unless both ends state a stage,
     draft-suppressed, gate with `--deny W758`. It is the only signal for the many models with
     windows and no staged Configuration (`model_gti/` is one), and the remedy is a decision either
     way: narrow the window or move the mechanism later.
   - (c) Opt-in under `[variability] realisation_overlap = true`, like `W756`.
2. **Which element types take `realisedAt:`.**
   - (a) Only the types that take `implementedBy:` today (`Part`, `PartDef`, `Interface`,
     `InterfaceDef`).
   - **(b) Recommended:** every SysML definition and usage kind, architecture and behaviour; `W047`
     on native process types. `model_gti/` consumes its `load` parameters in `StateDef` machines,
     which (a) would exclude.
   - (c) Every element type.
3. **Effective stage and mixed mechanisms.**
   - **(a) Recommended:** own `realisedAt:`, else that of the definition it is `typedBy:`, else its
     `supertype:` chain; no inheritance from a package. A usage inherits its definition's
     realisation, as it inherits its features. An element with mixed mechanisms is split.
   - (b) Own field only, no inheritance.
   - (c) (a), plus a map form of `implementedBy:` entries (`{path, realisedAt}`) for an element whose
     artefacts differ, judged per entry for `consumedBy:` paths and with the earliest for the
     element's own edges.
4. **Generators and the contract.**
   - **(a) Recommended:** no derived stage for a generator. Each `parameters[]`/`features[]` item of
     the request gains an optional `latestAccepted` (the earliest `realisedAt:` or derived stage among
     the consumers present in the product, omitted when none states one), so a generator can map it
     (aconfig: `READ_ONLY` when earlier than `runtime`). Omitted when empty, so the `contractHash` of
     a model with no `realisedAt:` is unchanged.
   - (b) An optional `realisedAt` on `[plugins.<alias>]`; `generate` reports every item in the
     contract open after it. The core cannot know which items a generator writes, so this
     over-reports.
   - (c) Nothing in the contract.
5. **A mechanism label.**
   - **(a) Recommended:** the stage only. The check needs nothing more, and `implementedBy:` plus the
     element's documentation already says how it is realised.
   - (b) An optional free-text `mechanism:` beside `realisedAt:` (`ifdef`, `module`, `sysfs`), shown
     by readers and never checked.
   - (c) A closed `mechanism:` enumeration with stages mapped in `.syscribe.toml`, from which
     `realisedAt:` is derived.
6. **Field name.**
   - **(a) Recommended:** `realisedAt:`, read as "this element is realised at `compile`, so what it
     consumes must be decided by then". It names the mechanism's stage and cannot be mistaken for a
     window.
   - (b) `latestBindingTime:` reused on design elements. It is shorter, but it means "may still be
     decided until", the opposite reading for a consumer, and `ADR-SYS-BT-002` reserves binding-time
     fields for `FeatureDef` and parameters.
   - (c) `acceptsUntil:`.
