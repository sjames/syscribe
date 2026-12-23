---
type: ADR
id: ADR-SYS-HPLE-002
name: "Two-level feature models (spec §9.9) are retired: every variability link points from the user to the used — one catalogue with downward requires/excludes/drives in a model, subConfigurations with cross-tier constraints and opt-in exports across product lines"
status: accepted
tags:
  - variability
  - product-line
  - multi-repo
  - feature-model
---

## Governing principle

**A lower level is never aware of an upper level.** Every variability link points from the
user to the used, at every level: from a system feature to the component feature it needs, from
a driving parameter to the parameter it drives, from a consolidating `Configuration` to the
lower-tier `Configuration` it consolidates. A component package of one catalogue, and a lower-tier
product line in its own repository, names nothing above it, so it can be reused by any number of
users without change. (Owner decision, 2026-12-23. It generalises `REQ-TRS-HPLE-005` from
"across repositories" to "at every level, including inside one model".)

## Context

GH #618, from the PLE standards review of 2026-12-22. Spec §9.9 (*Two-Level Feature Models*)
describes one way to relate a system product line to the product lines of its components.
`ADR-SYS-HPLE-001` (§14.7, `subConfigurations:`) describes another. Both address the concept that
ISO/IEC 26580:2021 clause 6.6 calls a *hierarchical product line of product lines*. §9.9 has never
been implemented. This ADR decides what becomes of it.

### What §9.9 specifies

§9.9 splits variability into a system feature model (`SystemFeatures/`, customer-visible) and one
component feature model per subsystem (`<Package>/Features/`). Its rules:

- **S1.** A system `Configuration` selects system features only. It never names a component
  `Configuration`.
- **S2.** A component `Configuration` declares `satisfies:`, a list of the system `FeatureDef`s it
  realises (spec §9.8 field table: "the sole top-down binding in the two-level model").
- **S3.** To resolve a system `Configuration`, the tool scans every component `Configuration` in
  the model and takes those whose `satisfies:` meets the selected system features.
- **S4.** For each selected system feature, at least one component `Configuration` must satisfy
  it (`E210`), and no more than one per package (`E211`).
- **S5.** A component `FeatureDef` may declare `contributesTo:`, the system `FeatureDef` it
  partly realises (§9.6 field table, "fine-grained two-level traceability"). An unresolved target
  is `E214`. A component feature with no `contributesTo:` and no `excludes:` naming a system
  feature is the informational `W013`.
- **S6.** A component `FeatureDef` must not name a `FeatureDef` of another component's feature
  model. Every cross-component constraint lives in the system model.
- **S7.** A component parameter declares `bindTo: <system feature>.<param>` and takes the value
  the system `Configuration` binds. Its own `range:` narrows the value (`E202`).
- **S8.** §9.12 lists the graph edges `Satisfies` (component `Configuration` to system
  `FeatureDef`) and `ContributesTo` (component to system `FeatureDef`); §9.5 design principles 1
  and 5 describe the two levels and the `satisfies:` link.

### What the tool does today

Checked against the code (`crates/`) and with a scratch model of a vehicle line and a battery
line in the scratchpad (one repository, then two):

- **No code emits `E210`, `E211`, `E214` or `W013`.** Spec §9.11 lists them as *Not yet
  implemented*. They have no row in `prompts/spec/validation.md` or `docs/validation/rules.md`,
  and no `explain` entry.
- **`contributesTo:` is parsed and ignored.** `RawFrontmatter`/`Frontmatter` carry
  `contributes_to` and nothing reads it. Because it is a known field it does not raise `W047`, and
  a dangling target is silent: `examples/single-file-feature-model` names
  `SystemFeatures::Comms`, which does not exist, and validates clean.
- **`satisfies:` on a `Configuration` is an unchecked link.** `links` lists it. A target that
  resolves to nothing raises nothing either.
- **A component `Configuration` cannot be valid as §9.9 describes it.** The validity checks
  (`E216`–`E220`, `E244`) and `feature-check --deep` judge every `Configuration` against the
  model's whole feature tree. `featureModel:` is required (`E201`) but nothing scopes by it (it is
  read only as a default by `new`). In the scratch model the system `Configuration` gets `E217`
  for the battery's alternative group, and the component `Configuration` gets `E217` for the
  system's alternative group. Implementing §9.9 therefore needs `featureModel:` scoping first,
  which changes the meaning of every validity check, `matrix`, projection and the SAT encoding.
- **`bindTo:` (S7) is implemented**, within one model, for any two `FeatureDef`s (not only a
  "component" one): `provenance` shows the propagated value (`bindTo <source>`), `E202` is raised
  by `feature-check` (not by `validate`), and `E229` covers its binding window.
- **The single-model form already works without §9.9.** One `Configuration` selecting both the
  system and the component features, a `requires:` from a system feature to the component feature
  that realises it, and `bindTo:` for the parameter validate clean; selecting the other component
  feature gives `E219` naming both.
- **Across repositories, the system-to-component constraint cannot be written.** In the two-repo
  scratch (`subConfigurations:`), `requires: [FEAT-PACK-LFP]` on the vehicle's `Long` feature
  (the LFP pack feature lives in the battery repo) gives `E212` (unresolved) in `feature-check` and
  a wrong `E219` (judged against the vehicle's own selection only). A long-range vehicle that
  consolidates the NMC pack therefore passes unnoticed. `ADR-SYS-HPLE-001` lists cross-tier
  constraints as out of scope.

Uses of §9.9 in this repository: `examples/single-file-feature-model` (`contributesTo:` on
`DataLink`, plus a README row); `docs/model-guide/variability.md` (field list in the
single-file section); `prompts/spec/fields.md` (the `contributesTo` row); the spec (§9.5 design
principles 1 and 5, the §9.6 field table and §9.6a entry shape, the §9.7 `bindTo` row and
*Two-level parameter propagation*, the §9.8 `satisfies` row, §9.9, the §9.11 rows and the note
after them, the §9.12 edges, the field index); `qual/Requirements/REQ-TRS-FM-002.md` (the *out of
scope* line naming `E210`/`E211`) and `qual/Requirements/REQ-TRS-FM-005.md` (field list). No
model under `model/`, no other example, no test and no qualification fixture uses
`contributesTo:` or a `Configuration` `satisfies:`.

The catalogue tests (`crates/syscribe/tests/validation_docs_catalogue.rs`,
`catalogue_tests`) need a row only for an emitted code, and need any row of an unemitted code to
be marked *not yet implemented*, *not emitted* or retired. Removing the four spec rows, or
marking them retired, keeps both tests passing.

### §9.9 against the hierarchical model

| §9.9 rule | Status today | Equivalent under `ADR-SYS-HPLE-001` | Gap |
|---|---|---|---|
| S1 system Configuration selects system features only | Not possible: validity is judged over the whole tree | The upper tier's `Configuration` selects its own features and names the lower tier's `Configuration` in `subConfigurations:` | none |
| S2 component Configuration `satisfies:` system features | Unchecked link | none: the lower tier names nothing above it (`REQ-TRS-HPLE-005`) | the upper tier cannot say which of its features the chosen lower variant must realise |
| S3 resolution by scanning component Configurations | Not implemented | The upper `Configuration` names the lower one explicitly | none (explicit choice replaces the scan) |
| S4 `E210` completeness | Not emitted | `E516`–`E518` check that the named lower `Configuration` exists and is valid | no check that it realises the upper selection |
| S4 `E211` one per package | Not emitted | none | none needed (see Decision 4) |
| S5 `contributesTo:`, `E214`, `W013` | Parsed, ignored, silent | none | an informational link, duplicated by a `requires:` edge from the upper feature |
| S6 no cross-component constraints | Not enforced | Lower tiers are independent; cross-tier constraints out of scope | the upper tier cannot constrain the lower tier's features |
| S7 `bindTo:` from component to system parameter | Implemented within one model (`E202`, `E229`, provenance) | `parameterBindings:` written by the upper tier, transitively (`E519`, `E523`, `W513`) | none |
| S8 `Satisfies`, `ContributesTo` edges | No such edges | `subConfigurations:` link | none |

The one capability §9.9 promises that neither the single model nor `ADR-SYS-HPLE-001` provides
is a check that the selection of the upper level is realised by the selection of the lower level
when the levels are separate product lines.

### Standards and tools

| Source | How levels relate | Who names whom | Cross-level constraints |
|---|---|---|---|
| ISO/IEC 26580:2021 | One feature catalogue (3.5) per product line; a feature may express customer-visible or implementation variability (3.4, note 1). Clause 6.6 *Support for a hierarchical product line of product lines* is a required tool capability (title from the published table of contents; the clause text was not available to this review). | — | Feature constraints (3.6) hold "for all member products", wherever the features live. |
| ISO/IEC 26550 | Domain engineering produces the platform, application engineering derives member products from it. A lower product line is a platform asset of the upper line. | The application side uses the domain side. | — |
| ISO/IEC 26558:2017 | A variability model, separate from the assets, with constraint dependencies (requires/excludes) between variants. It defines no hierarchy of product lines (from the standard's scope; the clause text was not re-read for this review). | — | Constraint dependencies between any variants of the model. |
| Gears (Krueger and Clements, *An Enterprise Feature Ontology*, INCOSE IS 2017) | Features are partitioned into *mixins*, which may separate customer-facing from implementation features within one production line. Production lines combine mixins; a production line may include other production lines (*production line of production lines*): "An imported production line appears as a column in the matrix of its parent ... Rows in the imported production line become available as cell choices in that column." | The parent imports and picks a named profile of the child. | "Imported mixins are used to manage feature dependencies and constraints across subsystems." |
| pure::variants (User's Guide 6.2.1 *Hierarchical Variant Composition*) | A *Variant Reference* links a concrete lower VDM ("The selections in the linked VDM are locked"); a *Variant Collection* links a configuration space with a variation type; a *Variant Instance* creates an editable instance. Recursion is allowed. | The parent links the child. | Element names of a linked variant are prefixed with the link element's name, so the parent's restrictions can name them. |
| FeatureIDE (Schröter et al., multi product lines 2013; *Feature-model interfaces*, ICSE 2016) | Feature models are composed; a feature-model interface exposes a subset of a lower model's features to the model using it. | The using model refers to the interface. | Constraints over the exposed features. |
| Czarnecki, Helsen, Eisenecker 2005 | Staged configuration by specialization, or multi-level configuration in which each stage has its own feature model. | Each level is configured in its own stage. | Choices at one level constrain the next. |
| Kconfig | One symbol namespace; `source` includes files. No levels. | — | `depends on`/`select` across any file. |

Every tool that supports hierarchy has the upper level name the lower level (an explicit pick)
and lets the upper level constrain the lower level's features. None has a lower level declare
which upper feature it realises, and none resolves the lower variant by scanning for one. §9.9's
`satisfies:`/`contributesTo:` direction (lower names upper) is the coupling `ADR-SYS-HPLE-001`
decision 3 rejected. Within one product line, the tools keep one catalogue and partition it
(Gears mixins, packages), which is what the single-model form already does.

### The same example three ways

A vehicle line with features `Long` and `Standard` consumes a battery line with an alternative
group `Pack` = `Nmc` | `Lfp` and a parameter `capacityKwh`. A long-range vehicle needs the LFP
pack.

*§9.9 as written* (one repository): the battery `Configuration` carries
`satisfies: [SystemFeatures::LongRange]`, `Lfp` carries `contributesTo: SystemFeatures::LongRange`
and `capacityKwh` carries `bindTo: SystemFeatures::LongRange.packCapacityKwh`. The vehicle
`Configuration` selects `LongRange` and the tool finds the battery `Configuration`. Today both
`Configuration`s fail `E217`, the link is never checked, and a second battery `Configuration`
that also realises `LongRange` would be `E211` even though choosing between them is the
integrator's decision.

*One model, today* (no new mechanism):

```yaml
# SystemFeatures/LongRange.md
type: FeatureDef
id: FEAT-VEH-LR
name: LongRange
parentFeature: SystemFeatures::Vehicle
groupKind: optional
requires: [FEAT-PACK-LFP]        # the system feature names the component feature
parameters:
  - name: packCapacityKwh
    type: ScalarValues::Real
    isRequired: true
# Battery/Features/Lfp.md — no reference upwards, or bindTo: if a parameter is shared
# Configurations/CONF-VEH-LR.md selects SystemFeatures::LongRange and Battery::Features::Lfp
```

*Two product lines, this decision*: the battery repository is unchanged and has no reference to
any vehicle. The vehicle repository writes:

```yaml
# vehicle: Features/Long.md
type: FeatureDef
id: FEAT-VEH-LONG
name: Long
parentFeature: Features::Range
groupKind: optional
requires: [FEAT-PACK-LFP]        # names a FeatureDef of the consolidated battery line
---
# vehicle: Configurations/CONF-VEH-LONG.md
type: Configuration
id: CONF-VEH-LONG
featureModel: Features
features: { Features::Range: true, Features::Long: true }
subConfigurations: CONF-PACK-LFP          # explicit pick (Gears column, pure::variants Variant Reference)
parameterBindings:
  Features::Pack.capacityKwh: 100.0       # unchanged ADR-SYS-HPLE-001 transitive binding
```

Naming `CONF-PACK-NMC` instead gives `E219`: `Long` requires `FEAT-PACK-LFP`, which no
consolidated `Configuration` selects.


## Decision

1. **§9.9 is retired as a mechanism.** `contributesTo:` (on any element), `satisfies:` on a
   `Configuration`, rules S1–S6 and S8, and the codes `E210`, `E211`, `E214` and `W013` are
   removed from the format. No behaviour changes, because none of them is implemented. Both §9.9
   links point upwards (the component names the system feature), which the governing principle
   forbids.

2. **Within one model, levels are packages of one feature catalogue, linked downwards.** System
   features and component features are `FeatureDef`s of one tree, placed in whatever packages
   suit the owners (ISO/IEC 26580 3.4 note 1; Gears mixins). The upper (using) feature states what
   it needs of the lower (used) feature with `requires:`/`excludes:` or `crossTreeConstraints:`,
   and passes a parameter value down with `drives:` (Decision 3). One `Configuration` selects
   features of every level. A component package names no system feature and no system parameter.

3. **`drives:` replaces `bindTo:`.** A `FeatureDef` parameter entry may declare
   `drives: <ref> | [<ref>, …]`, each `<ref>` the canonical dotted parameter reference
   `<FeatureDef>.<param>` (the `FeatureDef` by qualified name or `FEAT-*` id, as a
   `parameterBindings:` key). The parameter that declares `drives:` is the *driver*; each named
   parameter is *driven*.

   ```yaml
   # Features/Vehicle/Long.md — the system feature, the user
   type: FeatureDef
   id: FEAT-VEH-LONG
   name: Long
   requires: [FEAT-PACK-LFP]
   parameters:
     - name: packCapacityKwh
       type: ScalarValues::Real
       isRequired: true
       drives: [Features::Battery::Pack.capacityKwh]
   ---
   # Features/Battery/Pack.md — the component feature, the used: names nothing above it
   type: FeatureDef
   id: FEAT-PACK
   name: Pack
   parameters:
     - name: capacityKwh
       type: ScalarValues::Real
       range: "40..120"            # narrowing constraint on the driven value (E202)
   ```

   - **Semantics.** An edge `driver drives T` means exactly what `bindTo: driver` on `T` means
     today: in a `Configuration`, `T` takes the driver's value, after `T`'s own binding (own or
     inherited) and `T`'s fixed `value:` and before `T`'s `default:`; `T`'s `range:` narrows it
     (`E202`); the binding-window check `E229` applies to the edge unchanged (the driven parameter
     is the dependent); `provenance` reports the source as `drives <driver>`. Migration is the
     mechanical inversion of each `bindTo:`.
   - **Checks.** A malformed entry (not a string or list of strings, not the dotted form) or a
     reference that resolves to no declared parameter of a `FeatureDef` of the same model is
     `E256`. A driven parameter with more than one distinct driver (any mix of `drives:` and
     `bindTo:`), a driven parameter that is fixed (`isFixed: true`, `value:`) or derived
     (`derivedFrom:`), a parameter that drives itself, and a cycle of `drives:` edges are `E257`.
     A `bindTo:` and a `drives:` that state the same edge count once (a half-migrated model is not
     a conflict).
   - **Scope.** A `drives:` reference resolves within its own model only. A reference that names
     a parameter reachable only through `subConfigurations:` is `E256`, and the message names
     `parameterBindings:` as the cross-tier mechanism (`ADR-SYS-HPLE-001`, unchanged).
   - **Name.** `drives` is used by no frontmatter field, parameter-entry field or reserved link
     name. A project may declare a user link type named `drives` under `[linkTypes]`; its instances
     live under `links:` on an element, a different place from a parameter entry, so the two do
     not collide.

4. **`bindTo:` is deprecated and still honoured.** A `bindTo:` on a parameter entry keeps its
   current meaning and raises `W256`, whose message gives the `drives:` entry to write on the
   driver (`drives: [<feature>.<param>]` on `<target>`). `W047` is not used: it means "unknown
   top-level key, ignored", while `bindTo:` is a parameter-entry key that still takes effect (the
   precedent is `W075` for the deprecated transition keys). Removing `bindTo:` is a later
   decision, taken once the qualification fixtures, tests and documentation no longer use it.

5. **Across product lines, the upper tier picks the lower variant by name and may constrain it.**
   - `subConfigurations:` names the lower-tier `Configuration` explicitly (qname, `CONF-*` id or
     mount path, `ADR-SYS-HPLE-001`). There is no search for a variant that realises a feature
     or a requirement.
   - An upper-tier `FeatureDef`'s `requires:`, `excludes:` and `crossTreeConstraints:` may name a
     `FeatureDef` reachable through `subConfigurations:` at any depth, by its peer-native
     qualified name, its `FEAT-*` id or a `repoImports:` mount path (§14.4). For each
     `Configuration` that selects the constrained feature, judged against the effective
     selections (after `derivedFrom:` inheritance and `overrides:`) of every `Configuration` in
     its consolidated subtree:
     - a `requires:` target in a lower tier is met when at least one `Configuration` of the
       subtree selects it; otherwise `E219`;
     - an `excludes:` target in a lower tier is violated when any `Configuration` of the subtree
       selects it; then `E220`;
     - a target that resolves neither locally nor in any loaded peer model stays `E212`;
     - the `E219`/`E220` message names the lower-tier `Configuration`s judged and the repository
       alias each was loaded from.
   - A `Configuration` with no `subConfigurations:` selects no lower-tier feature.
   - `feature-check --deep` on the upper tier adds, for each `Configuration`, the effective
     selection of its consolidated subtree as fixed facts (a lower-tier feature is true when any
     `Configuration` of the subtree selects it), so `E225` also reports a `Configuration` that
     violates a cross-tier constraint. The lower feature trees are not explored: void, dead and
     false-optional analysis (`E223`, `E224`, `W018`) stays within the upper tier's own tree.
   - Only the consolidating repository reports cross-tier findings. A lower tier's own validation
     never sees them, because it never names an upper tier.
   - `parameterBindings:` across tiers is unchanged (`E519`, `E523`, `W513`).

6. **A lower tier may publish an interface with `exports:` (opt-in).** A `Package` or
   `LibraryPackage` `_index.md` of a lower-tier model may declare `exports:`, a list of
   references to the features and parameters an upper tier may use:

   ```yaml
   # battery repo: Features/_index.md — the catalogue root the Configurations' featureModel: names
   type: Package
   name: Features
   exports:
     - Features::Pack::Nmc            # a FeatureDef: may be named in requires:/excludes:/crossTreeConstraints:
     - FEAT-PACK-LFP                  # by id
     - Features::Pack.capacityKwh     # a parameter: may be bound by parameterBindings:
   ```

   - **Where.** On a package `_index.md`, normally the catalogue root that the lower tier's
     `Configuration`s name in `featureModel:`. A package works for both authoring layouts (a
     `FeatureModel` sheet always sits in a package; a directory-per-feature catalogue has no
     sheet) and for a mixture of them, and it is where the other catalogue-wide keys already live
     (`parameterConstraints:`, `repoImports:`, `foreignFormat:`). `exports:` on any other element
     type is `W048` and is ignored.
   - **Coverage.** An `exports:` governs the `FeatureDef`s in its package's subtree; when packages
     nest, the nearest enclosing package that declares `exports:` governs. A `FeatureDef` under no
     declaring package is visible. A model that declares no `exports:` exposes everything, so no
     existing lower tier changes.
   - **Entries.** A `FeatureDef` reference (qualified name or `FEAT-*` id) exports the feature's
     selection; a dotted `<FeatureDef>.<param>` exports that parameter. Exporting one does not
     export the other. An entry that is not a string, is malformed, resolves to nothing, or
     resolves outside the declaring package's subtree is `E525`, reported in the lower tier's own
     validation.
   - **Check.** When the lower tier has an `exports:` that governs the named element, an upper
     tier that names a non-exported `FeatureDef` in `requires:`, `excludes:` or
     `crossTreeConstraints:`, or a non-exported parameter in a `parameterBindings:` key, gets
     `E524` in the consolidating repository. The message lists what the governing `exports:`
     offers, so a wrong guess can be corrected from the message.
   - **Not governed.** References inside one model (including `drives:`, which never crosses a
     tier) are not checked against `exports:`; a model is one catalogue. `subConfigurations:`
     entries are not governed: a lower tier's `Configuration`s are its published variants.
   - Precedent: FeatureIDE feature-model interfaces (Schröter et al., ICSE 2016), where a model
     using another refers only to the features its interface exposes.

7. **No uniqueness rule replaces `E211`.** Whether a vehicle consolidates one or two
   `Configuration`s of one battery line is the integrator's decision (two drive units are a real
   case). The cross-tier `requires:`/`excludes:` checks are written against the subtree as a whole.

8. **Migration.**
   - `contributesTo:` on any element, and `satisfies:` on a `Configuration`, raise `W047` with a
     message naming the replacement (a `requires:` on the upper feature, or `subConfigurations:`
     on the upper `Configuration`), following the precedent of `defaultValue:`
     (`ADR-SYS-CFGVAL-002`). Neither creates a link.
   - `E210`, `E211`, `E214` and `W013` keep their rows in spec §9.11 and the catalogues, marked
     *Retired, never emitted*, so the numbers are not reused.
   - `featureModel:` stays required on a `Configuration` and documented: it names the catalogue
     root used by `new`, the browser and, normally, the package that carries `exports:`. It is not
     a validity scope.
   - `bindTo:` follows Decision 4.

## Consequences

- **Users of §9.9 fields.** `contributesTo: X` on a component feature `F`: delete it, and if `X`
  needs `F`, add `F` to `X`'s `requires:`. `satisfies: [X]` on a component `Configuration`: in one
  model, merge its selections into the system `Configuration` (or a shared `derivedFrom:` base);
  across repositories, name it from the upper `Configuration`'s `subConfigurations:` and state the
  need as a `requires:` on `X`. In this repository the only use is
  `examples/single-file-feature-model` (`DataLink`), whose target does not exist; the line and its
  README row are deleted.
- **Users of `bindTo:`.** For each `bindTo: S.p` on parameter `q` of feature `T`, delete it and
  add `T.q` to `drives:` on parameter `p` of `S`. Until then the model keeps working and shows
  `W256` (a warning: exit status unchanged unless gated with `--deny W256`). In this repository
  `bindTo:` appears in no example; it appears in qualification fixtures and test scripts
  (`TC-TRS-FM-003`, `TC-TRS-BT-008`, `TC-TRS-BT-021`, `TC-TRS-HPLE-005`), Rust tests
  (`binding_windows`, `hple_isolation`, `provenance_sources`, `sm_run`, `generator_variability`),
  the qualification requirements that name it, the spec, the docs and the help topics. Those
  migrate with the code change; a test that asserts no warning on a `bindTo:` fixture is updated
  or migrated then.
- **Spec.** §9.5 design principles 1 and 5 are rewritten (the governing principle; one catalogue;
  levels are packages; across product lines see §14.7). §9.6 loses the `contributesTo` row and
  §9.6a's entry shape loses it. §9.7 gains a `drives` row; the `bindTo` row is marked deprecated
  (`W256`) without the "component-level only" and `SystemFeatures::` wording; the *Propagated*
  kind is described by `drives:`; *Two-level parameter propagation* becomes *Parameter
  propagation (`drives:`)*. §9.8 loses the `satisfies` row and states what `featureModel:` is.
  §9.9 is replaced by a short section *Levels of variability* (Decision 2, pointing to §14.7).
  §9.11 marks `E210`, `E211`, `E214`, `W013` retired and gains `E256`, `E257`, `W256`. §9.12
  drops the `Satisfies` and `ContributesTo` edges and replaces `ParameterBoundTo` (component to
  system) with `Drives` (driver to driven). §14.7 gains *Cross-tier feature constraints*
  (Decision 5) and *Lower-tier interface* (`exports:`, Decision 6, `E524`/`E525`), and removes
  cross-tier constraints from *Out of scope*. The field index drops `contributesTo` and gains
  `drives` and `exports`.
- **Catalogues and help.** New rows in `prompts/spec/validation.md` and
  `docs/validation/rules.md`: `E256`, `E257`, `W256`, `E524`, `E525`. Changed rows: `E202` and
  `E229` (driven value; both `drives:` and `bindTo:`), `E212`, `E219`, `E220` (cross-tier),
  `E225` (consolidated selections as facts), `W047` (the two migration messages), `W048`
  (`exports:` on a non-package). Rows `E210`, `E211`, `E214`, `W013` are added marked retired.
  `prompts/spec/fields.md` drops `contributesTo` and gains `drives` and `exports`; `explain`
  answers follow the rows; `syscribe template FeatureDef` shows `drives:` and not `bindTo:`.
  `prompts/create-model.md` replaces its `bindTo:` guidance with `drives:`.
  `docs/model-guide/variability.md` gains *Levels of variability* (Decisions 2–3, the
  vehicle/battery example) and the Gears/pure::variants terminology rows;
  `docs/model-guide/multi-repo.md` and `examples/hple-multitier/` gain a cross-tier `requires:`,
  its `E219`, and an `exports:` with its `E524`.
- **Qualification model.** `qual/Requirements/REQ-TRS-FM-002.md` (out-of-scope line),
  `REQ-TRS-FM-005.md` (entry field list) and the requirements that describe `bindTo:` need the
  owner's edit; this ADR does not change them.
- **JSON contract.** The provenance source kind `drives` is added; `bindTo` stays for a value
  propagated by a deprecated `bindTo:`. Additive.
- **Code (later, separate change).** Remove `contributes_to` from `RawFrontmatter`/`Frontmatter`
  so the key falls to `W047`, with a tailored message; add the `Configuration`/`satisfies:` case;
  read `drives:` into the same propagation edges `bindTo:` feeds today (`feature_model`,
  `provenance`, `params`, `placeholders`, `residual`, `knockout`, `generator_api`,
  `resolved_variability`); add `E256`/`E257`/`W256`; let `E212`/`E219`/`E220` resolve and judge
  cross-tier targets through the peer models `sub_configuration_findings` already loads; add the
  subtree facts to the `--deep` encoding; read `exports:` in each loaded peer (`E524`, `E525`).
  `ADR-SYS-HPLE-001` stays accepted and is not edited; this ADR extends it.
- **Risk.** Cross-tier `requires:` makes an upper tier's validity depend on the lower tier's
  current content. That dependence already exists for `E518`, and `[repos]` `ref:` pinning
  (`W510`/`W511`) controls it; `exports:` lets a supplier narrow what an integrator can depend on.

## Alternatives considered

- **Implement §9.9 as written.** Rejected. It needs `featureModel:` scoping first, which changes
  every validity check, projection, `matrix` and the SAT encoding. The scan (S3) chooses the
  component variant implicitly, and `E211` forbids offering two component variants for one system
  feature, which leaves no place to choose between them. The lower level names the upper level
  (`satisfies:`, `contributesTo:`), which the governing principle forbids. `satisfies:` already
  means "this architecture element realises this requirement", with `E312`/`E313` attached; a
  second meaning on `Configuration` would make it ambiguous. S6 forbids cross-component
  constraints, which ISO/IEC 26580 3.6 and Gears imported mixins exist to express.
- **Fold §9.9 into the single model** by keeping `contributesTo:` as an informational, checked
  trace link (implement `E214` only). Rejected. It duplicates the `requires:` edge from the upper
  feature, points upwards, and adds a field without a check that matters.
- **Keep upward `bindTo:` as the parameter mechanism.** Rejected. The component parameter names
  the system parameter, so a component package cannot be reused under another system package
  without editing it, and one catalogue would carry feature links pointing down
  (`requires:`) and parameter links pointing up (`bindTo:`) for the same relationship. Kept only
  as a deprecated, honoured alias (Decision 4) so that existing models keep their values.
- **Make `exports:` required for a lower tier.** Rejected. Every existing lower tier would stop
  being consolidatable until it is edited, against `REQ-TRS-HPLE-005` (no authoring change to
  act as a lower tier). Opt-in lets a supplier publish an interface when it wants one.
- **Select the lower variant by requirement or by feature** (the upper tier states what it needs;
  the tool picks a lower `Configuration` that realises it). Rejected. It is the §9.9 scan (S3)
  again: the choice is implicit, ambiguous when several variants match, and the upper tier's
  result changes when the lower repository adds a `Configuration`. Gears and pure::variants pick
  the child explicitly; the explicit pick plus the Decision 5 check covers the need.
- **Retire §9.9 and add nothing** (keep cross-tier constraints out of scope, as in
  `ADR-SYS-HPLE-001`). Rejected: a long-range vehicle could consolidate a pack that cannot deliver
  it and nothing would report it.
- **pure::variants-style *Variant Collection*: a `FeatureDef` whose alternatives are lower-tier
  `Configuration`s**, so the upper feature model chooses the lower variant. More expressive, but
  a new kind of feature; a Syscribe `Configuration` is concrete, so the explicit pick plus the
  Decision 5 check covers the need. Can be added later without changing this decision.
- **Scope `Configuration` validity by `featureModel:`** so that one repository can hold several
  independent feature models. Separate repositories with `[repos]` already give independent
  feature models with versioning; a second way inside one repository is not needed for GH #618.
- **Other names for `drives:`.** `propagatesTo:` (longer, and "propagation" also describes
  `derivedFrom:`), `feeds:`, `bindsTo:` (too close to `bindTo:` to read as its inverse). `drives`
  says which end is in charge.

## Owner decisions (2026-12-23)

1. **Retire §9.9** (`contributesTo:`, `satisfies:` on a `Configuration`, `E210`/`E211`/`E214`/
   `W013`, the `Satisfies`/`ContributesTo` edges) — Decision 1.
2. **Downward everywhere, including inside one repository.** `bindTo:` is deprecated (honoured,
   with `W256`) and replaced by `drives:` on the driving parameter; within one repository, levels
   are packages of one catalogue linked by downward `requires:`/`excludes:` and `drives:` —
   Decisions 2–4.
3. **Across product lines,** `subConfigurations:` picks the lower variant by name only; the
   upper tier's `requires:`/`excludes:`/`crossTreeConstraints:` may name a lower-tier
   `FeatureDef`, judged against the effective selections of the consolidated subtree (`requires:`
   met when any selects the target, `excludes:` violated when any does; `E219`/`E220`/`E212`);
   `feature-check --deep` adds the consolidated selections as fixed facts (`E225`); only the
   consolidating repository reports; `parameterBindings:` across tiers unchanged — Decision 5.
4. **Opt-in lower-tier interface `exports:`** on a package `_index.md`; if declared, naming
   anything else from an upper tier is `E524`; a malformed or unresolved entry is `E525`; if
   absent, everything is visible — Decision 6.
5. **Migration:** `contributesTo:`/`Configuration` `satisfies:` → `W047` naming the replacement;
   `E210`/`E211`/`E214`/`W013` kept as *Retired, never emitted*; `featureModel:` stays required
   and documented; the qualification requirements `REQ-TRS-FM-002`/`REQ-TRS-FM-005` need text
   edits by the owner — Decision 8.

## Sources

- ISO/IEC 26580:2021, *Methods and tools for the feature-based approach to software and systems
  product line engineering*, 3.4 (note 1), 3.5, 3.6, table of contents entry 6.6 (published
  preview) — https://www.iso.org/standard/43139.html
- ISO/IEC 26550:2015, *Reference model for product line engineering and management* (domain and
  application engineering, platform).
- C. Krueger, P. Clements, "An Enterprise Feature Ontology for Feature-based Product Line
  Engineering and Operations", INCOSE International Symposium 2017 (mixins, production lines,
  production line of production lines, imported mixins) —
  https://biglever.com/wp-content/uploads/2018/11/PLE_Feature_Ontology_INCOSEIS2017.pdf
- pure::variants User's Guide, 6.2.1 *Hierarchical Variant Composition* —
  https://www.pure-systems.com/pv-update/additions/doc/latest/com.ps.consul.eclipse.ui.doc/ch06s02.html
- R. Schröter, N. Siegmund, T. Thüm, "Towards modular analysis of multi product lines", SPLC 2013
  workshops — https://www.se.cs.uni-saarland.de/publications/docs/SST13.pdf ; R. Schröter,
  S. Krieter, T. Thüm, F. Benduhn, G. Saake, "Feature-model interfaces: the highway to
  compositional analyses of highly-configurable systems", ICSE 2016, 667–678.
- K. Czarnecki, S. Helsen, U. Eisenecker, "Staged configuration through specialization and
  multilevel configuration of feature models", *Software Process: Improvement and Practice*
  10(2), 2005, 143–169 — https://gsd.uwaterloo.ca/publications/view/65.html
- Linux kernel, *Kconfig Language* (`source`, `depends on`, `select`) —
  https://docs.kernel.org/kbuild/kconfig-language.html

## Addendum (2026-12-23): names and scope confirmed

The owner accepted the names and placements as written (`drives:` on a parameter entry with
`E256`/`E257`/`W256`; `exports:` on the catalogue's `Package` `_index.md` with `E524`/`E525`) and the
recommended scope: `exports:` does not govern `drives:` within one model; `drives:` stays within one
model (cross-tier values use `parameterBindings:`); only the owning tier's `exports:` governs a
feature reached through a middle tier; `exports:` does not govern which lower-tier Configurations
may be consolidated; the removal of `bindTo:` is a later decision. The qual requirement texts
(REQ-TRS-FM-002, FM-005 and the `bindTo:` requirements) are updated with the implementation.
