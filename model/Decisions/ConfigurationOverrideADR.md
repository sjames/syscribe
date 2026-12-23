---
type: ADR
id: ADR-SYS-CFGVAL-003
name: "A derived Configuration may override an inherited decision only by declaring it in overrides:, never one a staged ancestor closed"
status: proposed
tags:
  - variability
  - configuration
  - validation
---

## Context

GH #626, split from GH #619. The documentation now calls a `Configuration`'s `derivedFrom:`
*specialization* (staged configuration by specialization, Czarnecki, Helsen and Eisenecker 2005).
That is strictly true only of a staged chain. An unstaged child may *override* a decision of its
base: switch an inherited feature to `false` (or to `true`) or bind an inherited parameter to a
different value. A specialization never takes a decision back. This ADR decides whether an
override is allowed, reported, or forbidden, for feature selections and for parameter bindings.

The decision is filed in the `CFGVAL` area, not a new `CFGINH` area: the effective selection that
an override changes is defined by `ADR-SYS-CFGVAL-002` (decision 1 reads "own, inherited through
`derivedFrom:`"), the validity checks that judge the result are `ADR-SYS-CFGVAL-001`'s, and the
base inheritance requirement `REQ-TRS-VAR-007` exists only in the tool-qualification model
(`qual/Requirements/`), so `model/` has no inheritance area to extend.

### How inheritance works today (0.67.0-dev)

`crates/syscribe-model/src/config_inherit.rs` (spec §9.8 *Configuration inheritance*,
`REQ-TRS-VAR-007`):

- **Features.** The child's explicit selection is its base's explicit selection overlaid by the
  child's own `features:` map, keyed by canonical feature (a `FEAT-*` id and the qualified name name
  the same feature). A child entry always wins. Chains compose.
- **Parameter bindings.** Every own binding is kept; an inherited binding is kept unless the child
  binds the same `<feature>.<param>` or the child's **own** `features:` sets that feature to `false`.
- **Implied entries.** Inheritance runs first, over authored entries only. The feature-tree closure
  of `ADR-SYS-CFGVAL-002` then runs on each Configuration's explicit selection separately
  (`close_selections`). A base's implied ancestors and mandatory members are therefore **not
  inherited**; the child re-derives them from what it inherits plus what it sets.
- **Structural checks** (`analyse`, reported by the validator): `E234` base does not resolve
  (it must be local), `E235` base is not a `Configuration`, `E236` inheritance cycle, `E237` more
  than one base (a child with any of these inherits nothing), `E215` base not `approved`/`released`.
  None of them looks at the entries.
- **Staged chains** (`crates/syscribe-model/src/staging.rs`, `ADR-SYS-BT-001`): `E753` a
  derived Configuration binds at an earlier stage than its base; **`E754`** a *staged*
  Configuration flips a feature or rebinds a parameter to a different value that the nearest
  ancestor declaring the key decided, when that ancestor is *staged* ("an unstaged ancestor closes
  nothing"; equal values compare numerically, `1000` = `1000.0`); `E755`/`E756` narrowing.
- **Provenance.** `show` marks inherited entries `(inherited)` and `configure --json` reports
  `source.kind: own | inherited | implied | mandatory | abstract …`. An overriding entry is shown as
  plain `own`: nothing tells a reader that it replaced a base decision, or what the base said.

### What the code does with an override (measured, scratch models)

| Case | Result today |
|---|---|
| Unstaged child flips a base feature (`Map: true` → `false`) | Accepted silently; `source: own` |
| Unstaged child rebinds a base parameter | Accepted silently; `source: own` |
| Staged child flips / rebinds what a staged ancestor decided | `E754` |
| **Unstaged** child flips what a **staged** ancestor decided (`qual/fixtures/TC-TRS-BT-014/featclosed` with the child's `bindingStage:` removed) | **0 errors** — `E754` runs only when the child itself is staged, so dropping `bindingStage:` reopens every closed decision |
| Staged child flips what an unstaged ancestor decided | Accepted silently |
| Child sets an ancestor the base only *implied* to `false` (base names `Nav::Map`; child sets `Nav: false`) | `E244` on the child (`Map` inherited selected, parent explicitly deselected) |
| Child sets a mandatory member the base only *implied* to `false` | `E216` on the child |
| Child's override deselects a feature indirectly (child sets `Map: false`, so `Nav` is no longer implied and its mandatory `Gps` follows it) while the base bound `Gps.rate` | `E203` on the child: the inherited binding is kept, because only an **own** `false` on that exact feature drops it |

`REQ-TRS-BT-014` (model/) states the closing rule more broadly than the code: "A selection or value
bound by a `derivedFrom:` ancestor shall be closed: a descendant shall not rebind it". Read
literally it forbids every override; `REQ-TRS-VAR-007`'s acceptance criteria require one ("a child
that deselects a feature drops the inherited binding for it"). The two requirements disagree; the
code implements neither literally.

### Survey of overrides in this repository

Every `Configuration` with `derivedFrom:` under `model/`, `model_gti/`, `model_auto/`, `model_mg/`,
`model_sil/`, `examples/`, `qual/fixtures/` and `crates/*/tests/fixtures/` was compared, entry by
entry, with the effective value its base chain gives the same key (script over the frontmatter,
canonical keys, numeric values compared by value). Totals: `model/` 4 Configurations, 0 derived;
`model_gti/` 4, 0; `model_mg/` 2, 0; `model_auto/`, `model_sil/` none; `examples/` 27, 6 derived,
**all staged and none overriding** (`ple-fixture`, `staged-configuration`, `generators/aconfig`).
Every override found is a test fixture:

| File | Child ← base (stage) | Entry | Inherited → own | Purpose |
|---|---|---|---|---|
| `qual/fixtures/TC-TRS-VAR-007/ok/Configurations/CONF-V7-CHILD-001.md` | unstaged ← unstaged | `Features::Log` | `false` → `true` | override test (`REQ-TRS-VAR-007`) |
| `qual/fixtures/TC-TRS-VAR-007/ok/Configurations/CONF-V7-GRAND-001.md` | unstaged ← unstaged (via CHILD) | `Features::Wdt.timeoutMs` | `100` → `250` | grandchild rebinding |
| `qual/fixtures/TC-TRS-VAR-007/ok/Configurations/CONF-V7-NOWDT-001.md` | unstaged ← unstaged | `FEAT-V7-WDT` | `true` → `false` | deselection drops the inherited binding |
| `qual/fixtures/TC-TRS-VAR-007/override/Configurations/CONF-V7-OVR-001.md` | unstaged ← unstaged | `Features::Wdt.timeoutMs` | `100` → `5000` | out-of-range override gives `E205` on the child only |
| `qual/fixtures/TC-TRS-VAR-007/hple/peer/model/Configurations/CONF-V7P-CHILD-001.md` | unstaged ← unstaged | `Features::Log` | `false` → `true` | an inheriting peer consolidated through `subConfigurations:` |
| `qual/fixtures/TC-TRS-VAR-008/model/Configurations/CONF-VR-CHILD-001.md` | unstaged ← unstaged | `Features::Opt.gain` | `3` → `4` | `show` provenance |
| `qual/fixtures/TC-TRS-BT-014/featclosed/Conf/CONF-BT-B1.md` | `load` ← `compile` | `Features::Motor` | `true` → `false` | negative test, `E754` |
| `qual/fixtures/TC-TRS-BT-014/rebind/Conf/CONF-BT-B1.md` | `load` ← `compile` | `Features::Motor.kv` | `1000` → `1100` | negative test, `E754` |

Restatements (same value) occur in `TC-TRS-BT-014/same_value` (`1000` → `1000.0`, silent by
design), `TC-TRS-VAR-007/bad` (cycle fixtures) and `TC-TRS-VAR-008`. Inline Rust tests:
`config_inherit::tests::child_overrides_and_inherits` (unit test of the override); in
`crates/syscribe/tests/generator_variability.rs` a later stage deselects a feature its base left
*undecided* (`a_later_deselection_drops_the_inherited_binding_without_an_error`) — not an override,
since no ancestor decided the feature; `params_validity.rs` and `children.rs` override nothing. The
spec §9.8 example and `docs/model-guide/variability.md` *Configuration specialization* show an
override (`# overrides the base's selection`, `# overrides one binding`).

So no product model in the repository uses an unstaged override; the feature exists in the
format, its documentation and its tests.

### Standards and tools

| Source | Inherit or derive a configuration | Change an inherited decision |
|---|---|---|
| ISO/IEC 26580:2021 | A bill-of-features is "the set of feature selections" for one member product (3.1), checked against every feature constraint (8.4.5.2); the portfolio is the set of them. The terms define no derivation of one bill-of-features from another. | Not addressed. Each bill-of-features is judged on its own. |
| ISO/IEC 26550:2015, 26558:2017 | Reference model and variability modelling: variability binding and resolution of variation points per application. No configuration inheritance in their terms. | Not addressed. |
| Czarnecki, Helsen, Eisenecker 2005 | *Staged configuration by specialization*: each stage turns a feature model into one whose configurations are a subset of the previous one's. | Never: a specialization step only removes choices. |
| pure::variants (User's Guide 5.7 *Inheritance of Variant Descriptions*) | A VDM may inherit one or more VDMs; diamonds are allowed; self-inheritance is not. | "Selections inherited from a base Variant Description Model (VDM) cannot be changed directly within the inheriting VDM." An attribute value cannot be set in the inheriting VDM unless the base marks it *"Set value as new default"*, which "enable[s] overwriting in inheriting variant models". Conflicting selections or values between inherited VDMs are errors and the conflicting item is ignored. |
| Gears (BigLever; *multistage configuration trees*, US 10,657,467) | Partial feature profiles above fully bound profiles in a product family tree. | "Child profiles inherit and may not override the feature decisions made by their parents"; "children must honor the feature decisions made by their ancestors"; a downselected value is "no longer available for inclusion in partial or fully bound profiles in descendants". |
| FeatureIDE | Configurations and partial configurations of one feature model; decision propagation. No configuration-to-configuration inheritance is documented. | — (a manual decision is changed in place). |
| Kconfig `scripts/kconfig/merge_config.sh` (defconfig fragments) | A base `.config`/defconfig merged with fragments in command-line order. | **Allowed**: the last fragment wins, and the script prints `Value of <CFG> is redefined by fragment <file>:` with the previous and new values; `-s` (strict) turns a redefinition into a failure, `-Q` silences it; `-r` reports a redundant (same-value) entry. Used throughout Linux, Yocto (`.cfg` fragments) and Zephyr (overlay configs). |

The feature-model tools (pure::variants, Gears) forbid changing an inherited **selection**;
pure::variants lets an attribute (parameter) value be changed only where the base opted in. The
configuration-file world (Kconfig fragments) allows overrides of both, makes each one visible, and
offers a strict mode that forbids them. No source treats a silent override as acceptable.

## Decision

1. **Terms.** A Configuration with `derivedFrom:` *inherits* its base's decisions. A chain in
   which every decision taken is closed (a staged chain, decision 4) is **specialization**
   (Czarnecki 2005). An unstaged child that changes an inherited decision is **inheritance with
   override**. Spec §9.8, the `docs/model-guide/variability.md` terminology map (GH #619) and
   `help Configuration` use these names; "specialization" is no longer used for the unstaged form.
2. **What an override is.** An own entry of a Configuration is an *override* when the nearest
   ancestor on its `derivedFrom:` chain that *authors* the same key gave it a different value:
   - a `features:` entry whose `true`/`false` differs from that ancestor's authored entry for the
     same feature (canonical key);
   - a `parameterBindings:` entry whose value differs (numbers by value, as `E754`) from that
     ancestor's authored binding of the same `<feature>.<param>`.

   Restating the same value is not an override and stays silent. Setting a feature that no
   ancestor authored is not an override, even when the base's tree closure implied it (implied
   entries are re-derived per Configuration, decision 6) or left it undecided (the staged pattern
   of `REQ-TRS-GENVAR-005`).
3. **Overrides are allowed only where declared.** A Configuration declares the keys it overrides
   in an optional `overrides:` list (feature references or `<feature>.<param>` keys, in the forms
   `features:`/`parameterBindings:` accept). `validate` reports:
   - **`W234`** an override that `overrides:` does not list (the message names the ancestor and
     its value, and the line to add); raised for every status, not a guarded-write gate, gateable
     with `--deny W234`;
   - **`W235`** an `overrides:` entry that overrides nothing (no own entry for the key, the same
     value as the ancestor's, or no ancestor authors the key, including a Configuration without
     `derivedFrom:`);
   - **`E245`** a malformed `overrides:` (not a list of strings) or an entry that names no
     `FeatureDef` or declared parameter.

   `overrides:` is not inherited: each Configuration declares its own. A grandchild that changes
   what its parent overrode overrides the parent (the nearest author).
4. **A staged decision is closed for every descendant.** `E754` is raised when **any** descendant,
   staged or unstaged, gives a key a different value than the nearest ancestor that authors it,
   when that ancestor is staged. `overrides:` never reopens a closed decision: an override of a
   staged ancestor's decision is `E754` whether or not it is listed. A staged child of an *unstaged*
   ancestor follows decision 3. This makes `REQ-TRS-BT-014` hold as worded for staged ancestors and
   removes the bypass found above (drop `bindingStage:` to reopen a closed decision).
5. **Bindings follow the effective selection.** An inherited binding is dropped when the child's
   effective (closed) selection deselects its feature, not only when the child's own entry does.
   The declared feature override covers the dropped bindings; they need no `overrides:` entry of
   their own. A binding the child itself writes for a deselected feature stays `E203`.
6. **Implied entries.** A base's implied (tree-closure) entries are not inherited and cannot be
   overridden; a child entry that contradicts what its inherited entries imply is judged by the
   validity checks of `ADR-SYS-CFGVAL-001` on the child as its own violation (`E244` for an
   explicitly deselected ancestor, `E216` for an explicitly deselected mandatory member), as today.
   An inherited violation keeps naming the ancestor; one that an override removes is no longer
   reported on the child.
7. **Provenance.** `show` marks an override `(overrides CONF-X: <value>)`; `configure --json`
   and the other provenance outputs report `source.kind: "override"` with `from` (the ancestor) and
   `was` (its value). The change is additive: `own` keeps its meaning for an entry that overrides
   nothing.
8. **Not across tiers.** None of this crosses `subConfigurations:`. `derivedFrom:` stays local
   (`E234`); an upper tier already cannot rebind what a nearer tier binds (`E523`); `overrides:`
   names only keys of the Configuration's own `derivedFrom:` chain, and a key reached through a
   `subConfigurations:` tier is `E245`.
9. **Unchanged.** `E215`, `E234`–`E237` keep their meaning; a child with any of `E234`–`E237`
   inherits nothing and therefore overrides nothing. Single inheritance stays (`E237`), so the
   pure::variants conflict-between-bases case cannot arise.

## Consequences

- An override is visible in the file (`overrides:`), in `show` and in provenance, as Kconfig's
  "redefined by fragment" message makes it visible, and a project that wants the pure::variants /
  Gears rule (no override at all) gets it with `--deny W234` plus a review of `overrides:` lists.
- No product model changes: `model/`, `model_gti/`, `model_mg/` and every example raise no new
  finding (Context). The qual fixtures `CONF-V7-CHILD-001`, `CONF-V7-GRAND-001`,
  `CONF-V7-NOWDT-001`, `CONF-V7-OVR-001`, `CONF-V7P-CHILD-001` and `CONF-VR-CHILD-001` gain `W234`
  and get an `overrides:` list when the requirements are implemented; their test cases'
  expectations are reviewed then (the TVR files are regenerated by the owner, never by an agent).
  `TC-TRS-BT-014` is unchanged; it gains a fixture for an unstaged child of a staged base.
- A model that relied on an unstaged child to undo a staged decision gets `E754` (none in this
  repository).
- The `E203` on a child whose override indirectly deselects a bound feature disappears
  (decision 5); a `--config` projection of such a child changes only by losing a binding that
  `validate` already rejected.
- Codes: new `W234`, `W235`, `E245`; `E754` widened. `prompts/spec/validation.md`,
  `docs/validation/rules.md`, `explain`, spec §9.8/§9.11, `syscribe template Configuration`,
  `help Configuration`, `help --search override`, the authoring prompt and
  `docs/model-guide/variability.md` (terms of GH #619, the *Configuration specialization* section
  becomes *Configuration inheritance*, its example gains `overrides:`) are updated.
- `set`/`bind` on a derived Configuration that would create an override lists `W234` in the write
  delta; `bind --override` (and `set <C> overrides.add <key>`) records the declaration in the same
  write.
- `REQ-TRS-BT-014` gets an amendment (clarification) pointing to decision 4;
  `REQ-TRS-VAR-007` (qual model) gets one pointing to decisions 3 and 5.
- Requirements: `REQ-TRS-CFGVAL-013` to `REQ-TRS-CFGVAL-017`. They state the recommended answer to
  each open question below and change with the owner's answers.

## Alternatives considered

- **Keep overrides allowed and silent** (status quo), only renaming the unstaged form "inheritance
  with override". Cheapest; matches the code. Rejected as the recommendation: no tool or standard
  surveyed accepts a silent override, the staged-ancestor bypass stays, and a reader of a child
  file cannot tell a refinement from a reversal. Open question 5, option (a).
- **Forbid overrides (error), as pure::variants and Gears do for selections.** Makes every
  `derivedFrom:` chain a specialization and the terminology exact. Rejected as the default: it
  removes the "variant of a variant" pattern the format documents and tests, and it forces a
  base to stay minimal (a common base with one product that differs must be split into an extra
  abstract base). Kept as open question 5, option (d), and reachable per project with
  `--deny W234`.
- **Warn on every override, no marker.** Simple, but a deliberate, reviewed override then warns
  forever or needs a waiver mechanism; Kconfig's `-Q` is exactly that, project-wide. Open
  question 4, option (a).
- **Base-side permission** (pure::variants "Set value as new default"): the base marks which
  entries a child may change (`overridable:`). Puts the decision with the base's owner, as
  pure::variants does for attribute values, but a base must foresee every variant and every base
  edit is a re-review of all children. Open question 4, option (c).
- **Inline per-entry marker** (`Features::X: {value: false, override: true}`). Keeps the mark next
  to the value but changes the type of a `features:` value from boolean to map, which every reader,
  generator and the browser configurator parse. Rejected.
- **Multiple inheritance with conflict rules** (pure::variants). Out of scope; `E237` stays.

## Open questions

1. **Features and parameters alike?**
   (a) *Recommended:* one rule for both (decisions 2 and 3): an override of either needs
   `overrides:`.
   (b) Features as recommended; parameter overrides free and silent (closer to a Kconfig value
   override; pure::variants lets a default-marked attribute be overwritten).
   (c) Feature overrides forbidden (`E`), parameter overrides declared — the pure::variants split
   between selections and attribute values.
2. **Staged and unstaged.**
   (a) *Recommended:* a staged ancestor's decision is closed for every descendant, staged or not
   (`E754` widened, decision 4); `overrides:` cannot reopen it; an unstaged ancestor's decision
   follows decision 3 for staged and unstaged children alike.
   (b) Keep `E754` for staged children only (today), and document that an unstaged child may undo
   a staged chain.
   (c) Make an unstaged child of a staged base an error of its own (it must state a stage).
3. **Implied entries.**
   (a) *Recommended:* not inherited, not overridable; contradictions stay `E216`/`E244` on the child
   (decision 6), and inherited bindings follow the child's effective selection (decision 5).
   (b) As (a) but keep today's binding rule (drop only on an own `false`), leaving `E203` on the
   child for an indirect deselection.
   (c) Treat a child entry that changes the base's *effective* (closed) value of a feature as an
   override too, so `overrides:` must also name an implied feature the child switches off.
4. **How an override is declared.**
   (a) No marker; every override warns.
   (b) *Recommended:* child-side `overrides:` list (decision 3).
   (c) Base-side `overridable:` list (pure::variants "new default").
   (d) Both: a base may restrict which keys can be overridden, and a child declares the ones it
   does.
5. **Severity of an undeclared override.**
   (a) Silent, provenance only (status quo plus decision 7).
   (b) Opt-in warning (`[variability] undeclared_overrides = "warn"` in `.syscribe.toml`).
   (c) *Recommended:* always-on warning `W234`, every status, `--deny`-gateable; no product model
   in the repository is affected.
   (d) Error `E`: forbid an undeclared override; declared ones allowed.
   (e) Error for every override, declared or not (strict specialization; `overrides:` not
   introduced).
6. **Restating an inherited value.**
   (a) *Recommended:* silent, as `E754` treats it today.
   (b) An informational finding, as `merge_config.sh -r` reports a redundant entry.

## Sources

- ISO/IEC 26580:2021, *Methods and tools for the feature-based approach to software and systems
  product line engineering*, 3.1, 8.4.5.2 — https://www.iso.org/standard/43139.html
- ISO/IEC 26550:2015, *Reference model for product line engineering and management*; ISO/IEC
  26558:2017, *Methods and tools for variability modelling* (terms only; neither defines
  configuration inheritance).
- K. Czarnecki, S. Helsen, U. Eisenecker, "Staged configuration through specialization and
  multilevel configuration of feature models", *Software Process: Improvement and Practice*
  10(2), 2005.
- pure::variants User's Guide, 5.7 *Inheritance of Variant Descriptions* —
  https://www.pure-systems.com/pv-update/additions/doc/latest/com.ps.consul.eclipse.ui.doc/ch05s07.html
- BigLever Software, *Multistage configuration trees for managing product family trees*,
  US 10,657,467 B2 — https://patents.google.com/patent/US10657467 ; Gears hierarchical
  product lines — https://biglever.com/solution/gears/
- FeatureIDE wiki, *Configuration Editor* —
  https://github.com/FeatureIDE/FeatureIDE/wiki/Configuration-Editor
- Linux, `scripts/kconfig/merge_config.sh` —
  https://github.com/torvalds/linux/blob/master/scripts/kconfig/merge_config.sh
