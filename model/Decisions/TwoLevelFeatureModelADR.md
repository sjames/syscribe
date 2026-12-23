---
type: ADR
id: ADR-SYS-HPLE-002
name: "Two-level feature models (spec §9.9) are retired: one model keeps one feature catalogue, separate product lines compose through subConfigurations with cross-tier feature constraints"
status: proposed
tags:
  - variability
  - product-line
  - multi-repo
  - feature-model
---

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
   removed from the format. No behaviour changes, because none of them is implemented.
2. **Within one model, the two levels are a way of organising one feature catalogue.** System
   features and component features are `FeatureDef`s of one tree, placed in whatever packages
   suit the owners (ISO/IEC 26580 3.4 note 1; Gears mixins). A system feature states what it needs
   of a component with `requires:`/`excludes:` (or `crossTreeConstraints:`); a shared parameter
   uses `bindTo:`; one `Configuration` selects both levels. `bindTo:` (S7) is kept unchanged and
   is described as a link between two parameters of one model, not as a component-to-system
   mechanism.
3. **Across product lines, `subConfigurations:` is the only mechanism, and the upper tier may
   constrain the lower tier.** An upper-tier `FeatureDef`'s `requires:`, `excludes:` and
   `crossTreeConstraints:` may name a `FeatureDef` reachable through `subConfigurations:` at any
   depth, by its peer-native qualified name, its `FEAT-*` id or a `repoImports:` mount path,
   resolved like the other cross-repo references (§14.4). For each `Configuration` that selects
   the constrained feature:
   - a `requires:` target in a lower tier is met when the target is in the effective selection of
     at least one `Configuration` of its consolidated subtree; otherwise `E219`;
   - an `excludes:` target in a lower tier is violated when the target is in the effective
     selection of any `Configuration` of its consolidated subtree; then `E220`;
   - the message names the lower-tier `Configuration`(s) judged and the repository they come from.
   A target that resolves nowhere stays `E212`. A `Configuration` with no `subConfigurations:`
   selects no lower-tier feature. A lower tier never names an upper tier (`REQ-TRS-HPLE-005`
   unchanged), and `bindTo:` still never crosses a `subConfigurations:` boundary.
4. **No uniqueness rule replaces `E211`.** Whether a vehicle consolidates one or two `Configuration`s
   of one battery line is the integrator's decision (two drive units are a real case). The
   cross-tier `requires:`/`excludes:` checks above are written against the subtree as a whole.
5. **Migration findings.** `contributesTo:` on any element, and `satisfies:` on a
   `Configuration`, raise `W047` with a message naming the replacement (a `requires:` on the upper
   feature, or `subConfigurations:`), following the precedent of `defaultValue:`
   (`ADR-SYS-CFGVAL-002`).

## Consequences

- **Users of §9.9 fields.** `contributesTo: X` on a component feature `F`: delete it, and if `X`
  needs `F`, add `F` to `X`'s `requires:`. `satisfies: [X]` on a component `Configuration`: in one
  model, merge its selections into the system `Configuration` (or a shared `derivedFrom:` base);
  across repositories, name it from the upper `Configuration`'s `subConfigurations:` and state the
  need as a `requires:` on `X`. A model that used neither field sees no change. In this
  repository the only use is `examples/single-file-feature-model` (`DataLink`), whose target does
  not exist; the line and its README row are deleted.
- **Spec.** §9.5 design principles 1 and 5 are rewritten (one catalogue; levels are packages;
  across product lines see §14.7). §9.6 loses the `contributesTo` row and §9.6a's entry shape
  loses it. §9.7's `bindTo` row drops "component-level only" and the system-path wording, and
  *Two-level parameter propagation* becomes *Parameter propagation (`bindTo:`)*. §9.8 loses the
  `satisfies` row. §9.9 is replaced by a short section *Levels of variability* that states
  Decision 2 and points to §14.7. §9.11 drops `E210`, `E211`, `E214`, `W013` and the note naming
  them (or marks them retired, open question 5). §9.12 drops the `Satisfies` and `ContributesTo`
  edges. §14.7 gains *Cross-tier feature constraints* (Decision 3) and removes cross-tier
  constraints from *Out of scope*. The field index drops `contributesTo`.
- **Catalogues and help.** `prompts/spec/fields.md` drops the `contributesTo` row (today
  `help --search contributesTo` finds it there and in the `spec variability` topic read from the
  spec; `explain E210` already answers "Unknown finding code").
  `prompts/spec/validation.md` and `docs/validation/rules.md` change only in the `E212`, `E219`,
  `E220` and `W047` rows (cross-tier wording, the two migration messages). `explain E219`
  follows. `docs/model-guide/variability.md` drops `contributesTo` from the single-file field
  list and gains a short *Two levels* section (Decision 2 and 3, with the vehicle/battery
  example); `docs/model-guide/multi-repo.md` and `examples/hple-multitier/` gain a cross-tier
  `requires:` and the `E219` it produces. `prompts/create-model.md` does not mention §9.9 and
  needs no change. The *Terminology* table in `variability.md` gains the Gears *production line of
  production lines* and the pure::variants *Variant Reference* against `subConfigurations:`.
- **Qualification model.** `qual/Requirements/REQ-TRS-FM-002.md` (out-of-scope line) and
  `REQ-TRS-FM-005.md` (field list) need the owner's edit; this ADR does not change them.
- **Code (later, separate change).** Remove `contributes_to` from `RawFrontmatter`/`Frontmatter`
  so the key falls to `W047`, with a tailored message; add the `Configuration`/`satisfies:` case;
  let `E212`/`E219`/`E220` resolve and judge cross-tier targets through the peer models
  `sub_configuration_findings` already loads. `ADR-SYS-HPLE-001` stays accepted and is not
  edited; this ADR extends it.
- **Risk.** Cross-tier `requires:` makes an upper tier's validity depend on the lower tier's
  current content. That dependence already exists for `E518`, and `[repos]` `ref:` pinning
  (`W510`/`W511`) controls it.

## Alternatives considered

- **Implement §9.9 as written.** Rejected. It needs `featureModel:` scoping first, which changes
  every validity check, projection, `matrix` and the SAT encoding. The scan (S3) chooses the
  component variant implicitly, and `E211` forbids offering two component variants for one system
  feature, which leaves no place to choose between them. The lower level names the upper level
  (`satisfies:`, `contributesTo:`), the coupling `ADR-SYS-HPLE-001` decision 3 rejected for
  independent product lines. `satisfies:` already means "this architecture element realises this
  requirement", with `E312`/`E313` attached; a second meaning on `Configuration` would make it
  ambiguous. S6 forbids cross-component constraints, which ISO/IEC 26580 3.6 and Gears imported
  mixins exist to express.
- **Retire §9.9 and add nothing** (keep cross-tier constraints out of scope, as in
  `ADR-SYS-HPLE-001`). Smallest change. It leaves the one real gap open: a long-range vehicle may
  consolidate a pack that cannot deliver it and nothing reports it. Kept as option (b) of open
  question 1.
- **Keep `contributesTo:` as an informational, checked trace link** (implement `E214` only). It
  duplicates the `requires:` edge from the upper feature, points the wrong way across product
  lines, and an unconstrained link adds a field without a check that matters.
- **pure::variants-style *Variant Collection*: a `FeatureDef` whose alternatives are lower-tier
  `Configuration`s**, so the upper feature model chooses the lower variant. More expressive, but
  a new kind of feature; a Syscribe `Configuration` is concrete, so the explicit pick plus the
  Decision 3 check covers the need. Can be added later without changing this decision.
- **Scope `Configuration` validity by `featureModel:`** so that one repository can hold several
  independent feature models. This is what §9.9 silently assumed. Separate repositories with
  `[repos]` already give independent feature models with versioning; a second way inside one
  repository is not needed for GH #618 (open question 6).

## Open questions

1. **Cross-tier feature constraints: in this ADR or later?**
   (a) In this ADR, as Decision 3. *(recommended: it is the only capability of §9.9 not already
   available, and it follows Gears and pure::variants.)*
   (b) Retire §9.9 only; track cross-tier constraints as a follow-on issue.
   (c) Retire §9.9; cross-tier constraints stay out of scope permanently.
2. **Meaning of a cross-tier `requires:` when the subtree holds several `Configuration`s.**
   (a) Met when any `Configuration` in the consolidated subtree selects the target; `excludes:`
   violated when any does. *(recommended: simple, independent of how many variants are
   consolidated.)*
   (b) Met only by the `Configuration` consolidated from the target's own repository, every one of
   them if there are several.
   (c) Union all selections in the subtree and judge them as one selection (conflicts when two
   variants of one line choose different alternatives).
3. **`feature-check --deep` on an upper tier.**
   (a) Each consolidated `Configuration`'s effective selection is added as fixed facts, so a
   `Configuration` that violates a cross-tier constraint is reported by `E225` too; the lower
   feature trees are not explored. *(recommended)*
   (b) Leave the SAT encoding local; cross-tier constraints are checked by `validate` and
   `feature-check` only.
   (c) Add the lower feature trees as free variables, so dead/false-optional analysis spans
   tiers (for example, `Long` is dead because the battery line offers no LFP variant).
4. **Migration severity for `contributesTo:` and `satisfies:` on a `Configuration`.**
   (a) `W047` with a message naming the replacement, as for `defaultValue:`. *(recommended)*
   (b) A dedicated error, as `E025` is for `title:`.
   (c) Ignore silently.
5. **What happens to the codes `E210`, `E211`, `E214`, `W013`.**
   (a) Keep them in spec §9.11 marked *Retired, never emitted*, so the numbers are not reused.
   *(recommended)*
   (b) Delete the rows; they were never emitted and never catalogued.
6. **`featureModel:` is required on a `Configuration` but scopes nothing.**
   (a) Leave it as is in this ADR and state in §9.8 that it names the catalogue root used by
   `new` and the browser, not a validity scope. *(recommended)*
   (b) Make it a validity scope (several independent feature models in one repository).
   (c) Make it optional.
7. **Gate.** Should a cross-tier `E219`/`E220` be raised in a lower tier's own validation?
   (a) No: a lower tier never sees the constraint; only the consolidating repository reports it.
   *(recommended, follows from `REQ-TRS-HPLE-005`.)*
   (b) Yes, by loading every repository that consolidates it (not possible without upward
   references).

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
