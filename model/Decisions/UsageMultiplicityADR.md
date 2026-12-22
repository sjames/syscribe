---
type: ADR
id: ADR-SYS-USAGE-002
name: "A complete usage names a target for every mandatory reference and enough usages for every mandatory part, item and port; more usages than a feature allows is a warning everywhere"
status: proposed
tags:
  - format
  - references
  - multiplicity
---

## Context

GH #627 is a follow-up to GH #599 (`ADR-SYS-USAGE-001`) and GH #614. Rule 8 of
`ADR-SYS-USAGE-001` made completeness opt-in: a usage marked `isComplete: true` (or beneath a
package marked so) must give a value for every mandatory attribute it inherits, else `W685`
(`REQ-TRS-USAGE-009`). GH #614 extended this to the inline part, item and port entries of such a
usage. References and contained parts are the other half of a configuration: "a pump names its
supply" and "a pump has one or two filters".

**Reproduced on main at 62060c07** (binary `0.67.0-dev+62060c07`) with a scratch model:

```yaml
# Defs/Pump.md
type: PartDef
name: Pump
features:
  - {name: address, type: Attribute, typedBy: ScalarValues::Integer, multiplicity: "1"}
  - {name: supply, type: Part, isReference: true, typedBy: Defs::Supply, multiplicity: "1"}
  - {name: filter, type: Part, typedBy: Defs::Filter, multiplicity: "1..2"}

# Site/_index.md: isComplete: true
# Site/pump1.md
type: Part
name: pump1
typedBy: Defs::Pump
features:
  - {name: address, value: 3}
```

1. `pump1` names no `supply` and owns no `filter`. `validate` reports nothing. Without `address` it
   reports `W685`.
2. Three elements `Site/pump1/f1.md`..`f3.md`, each `typedBy: Defs::Filter` and
   `subsets: [Defs::Pump::filter]` (or `subsets: [filter]`): nothing. With only `typedBy:`:
   nothing. With `redefines:` on one of them: nothing.
3. An inline entry `{name: filter, multiplicity: "3"}` raises `W068`. That is the redefinition
   rule ("a redefinition may only narrow the redefined multiplicity",
   `structure_checks::redefinition_multiplicity_finding`), not a count of usages.
4. A child element `Site/pump1/supply.md` with `isReference: true` and `value: Site::nothere`
   redefines `supply` by name (`ADR-SYS-FMT-001` rule 2) and raises `E685`. So a reference value
   is already resolved and type-checked (`E685`/`W684`), and too many values in a `value:` list are
   already `E686`. Only a missing target is silent.
5. A usage marked `isComplete: true` on its own file (not via a package) checks its inline entries
   (GH #614) but not the usage elements it owns: `Site/pump1/f1.md` (a `Filter` with a mandatory
   `mesh`) raises nothing, while the inline entry `inl` of the same type raises `W685` for
   `inl.mesh`. `marked_complete` in `usage_values.rs` walks enclosing packages only, not enclosing
   usages.

**Where it lives.** `crates/syscribe-model/src/usage_values.rs`: `check_complete` (entry point,
called only when some element states `isComplete:`), `inherited_attributes`/`attributes_of`
(attribute names through `supertype:`/`typedBy:`/`subsets:`), `check_complete_own`,
`check_complete_entries`/`check_complete_entry` (GH #614), `given` (a value along the redefinition
chain or the type's `default:`) and `mandatory` (effective lower bound at least 1, from
`Ctx::info`, which applies the §7.6.3 default through `default_mult`). Multiplicity text is
parsed by `structure_checks::parse_multiplicity`. Redefinition by name and by reference is
`crate::redefinition::{find_member, redefined_by_ref}`. Under `--config`/`--all-configs`,
`projection::validate_projected` re-runs the whole validator on the projected elements, so
`W685` already runs per product.

**Corpus survey.** A Python prototype over `syscribe export --ndjson` of the same 31 roots as
`ADR-SYS-USAGE-001` (`model/`, `model_gti`, `model_auto`, `model_mg`, `model_sil`, 26
`examples/` roots). It looks at every `Part`/`Item`/`Port` usage typed by a definition that
declares a part, item or port feature (18 usages), and classifies what each owns:

| Root | usages | owned: explicit `subsets:`/`redefines:` | by name | type only, one exact match | type only, one specialising match | excess (explicit/name) | excess (+ specialising type match) |
|---|---|---|---|---|---|---|---|
| model | 7 | 0 | 0 | 0 | 0 | 0 | 0 |
| model_gti | 3 | 0 | 0 | 0 | 0 | 0 | 0 |
| model_auto | 3 | 1 | 0 | 0 | 2 | 0 | 1 |
| examples/sysmlv2-submodel | 4 | 0 | 0 | 0 | 0 | 0 | 0 |
| chat-to-code | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| other 26 roots | 0 | – | – | – | – | 0 | 0 |

No root sets `isComplete:`, so extending `W685` adds nothing anywhere. The single excess under a
specialising type match is a false positive. `model_auto`'s `Vehicle::PowertrainECU` (typed
`System::EngineECU`, which declares `primarySpeedSensor : Sensor [1]`) owns `crankSensor`
(`subsets:` it explicitly), `lambdaSensor : LambdaSensor` and `tpsSensor : ThrottlePositionSensor`.
The last two are other sensors, not speed sensors, but every sensor type specialises `Sensor`.

**What SysML v2 says** (`temp/sysml2_spec.pdf`, Part 1).

- *Multiplicity* (§7.6.1): a usage's multiplicity "constrains its cardinality, that is,
  the allowed number of values it may have for any instance of its featuring definition or usage".
  `wheels [4..8]` means each Vehicle has 4 to 8 wheels.
- *Defaults* (§7.6.3): with no declared multiplicity, a usage "inherits the multiplicity
  constraints of any other usages it subsets or redefines … If no tighter constraint is inherited,
  the effective default is … [0..*]". The `[1..1]` default applies only to an attribute, item,
  part or port usage owned by a definition or usage that has *no* owned subsetting or redefinition.
  So `f1 :> filter` with no multiplicity is `[1..2]`, not `[1..1]`, and four unmarked
  `w :> wheels` usages under `wheels [4]` are each `[4]`.
- *Subsetting* (§7.6.1, "Specialization"): "A subsetting usage has a subset of the values of the
  subsetted usage." The `truck` example gives `frontLeftWheel` … `rearRightWheel1` each the
  explicit multiplicity `1..1`, "together giving the minimum total multiplicity of 4", and makes
  further subsets optional with `0..1`. The specification only describes this reading. Subsetting
  features may share values, and KerML features are not disjoint unless declared so. Nothing in the
  abstract-syntax constraints (`validate*`/`check*`, §8.3) counts subsetting usages against a
  multiplicity. The only multiplicity constraint in SysML is
  `checkOccurrenceDefinitionMultiplicitySpecialization`. `ADR-SYS-USAGE-001` therefore added no
  `subsets:` count check (rule 8).
- *Redefinition* replaces the redefined usage in the redefining context. A usage that subsets
  another usage inherits its features and nested structure ("vehicle1 … inherit[s] the features and
  structure of vehicle"), so an inherited nested usage is a usage of the subsetting one too.
- *Implicit specialisation of nested usages.* A composite nested part usage implicitly subsets
  only the library feature `Items::Item::subparts` (`checkPartUsageSubpartSpecialization`), and an
  item usage `Items::Item::subitems`. SysML v2 never infers that a nested usage subsets or
  redefines a feature of its owner's definition from its *type*. Positional implicit redefinition
  exists only for connection ends (§7.13.2) and action parameters (§7.17.2).
- *Referential vs composite* (§7.6.1): "A referential usage represents a simple reference between a
  featuring instance and one or more values." Reference subsetting (`references`/`::>`) relates a
  usage to the feature whose values it refers to (perform, exhibit, end features). Cross features
  (`crosses`/`=>`) get their values only from connections: "cross features can only meet their
  minimum multiplicity constraints if such connections exist" (§7.13.2).
- SysML v2 makes an omitted inherited feature no error: it exists by inheritance. As with
  attributes, completeness is a configuration check of this format, not a language rule.

**What other tools do.**

- *Cameo / MagicDraw.* The UML completeness-constraints suite has `SlotMult2` ("checks if the
  number of Slot Values is in the multiplicity range", warning, for too few values). The search
  index of the same documentation describes a companion `SlotMult1` (too many values, severity
  error) that the fetched page did not show. Both apply to instance specifications, where each
  slot value is a distinct instance by construction. They do not apply to model-level usages.
- *SysML v2 Pilot Implementation.* It implements the abstract-syntax constraints. None counts
  nested usages against a multiplicity (as above), and the release notes name no such check.
- *Refinery-based SysML v2 validation* (Bajczi and Tóth, 2026). Its user-defined patterns include
  "Subsetting usage without explicit multiplicity" (`P3.pat`): the §7.6.3 inheritance pitfall
  this ADR's counting rule meets.

## Decision

1. **Mandatory references (extends `W685`).** A usage counted complete under `W685`'s rules
   (`isComplete: true` on it or the nearest enclosing package that states one, else not) needs a
   target for each referential part, item or port feature it inherits whose effective lower bound
   is at least 1. Referential means `isReference: true`, or a kind that implies it. A target is:
   - a `value:` on a declaration that redefines the feature (inline entry, or usage element, by
     name or by `redefines:`), or a `value:`/`default:` reached along its redefinition chain, as
     `given` already does for attributes;
   - a `references:` entry on such a declaration;
   - a `subsets:` entry on such a declaration that names a usage which is not a feature of the
     owner's own chain (open question 5);
   - one inherited through the usage's own `subsets:`/`typedBy:` chain.

   The number of distinct resolved targets must reach the lower bound. A missing one is listed in
   the usage's `W685` as `'supply' of 'Defs::Pump' (reference: no target)`. `isDerived: true`,
   `isComplete: false` and a `crosses:` feature are exempt. A cross feature's values come from
   connections, which this rule does not count.
2. **Mandatory parts, items and ports (extends `W685`).** For each composite part, item or port
   feature the usage inherits whose effective lower bound is at least 1, the usages that count for
   it (rule 3) must together reach that bound. Each one contributes its effective lower bound (its
   own `multiplicity:`, else §7.6.3). A redefining declaration stands for the whole feature. A
   shortfall is listed in `W685` as `'filter' of 'Defs::Pump' (1..2: 0 usages)`. Which features
   need explicit usages at all is open question 6. Recommended: not one that the definition already
   fixes, with a fixed multiplicity and a type that leaves nothing open.
3. **What counts for a feature.** A usage counts for feature `F` of the owner's chain when it is:
   - an inline `features:` entry of the usage, or a usage element it owns (child file), that
     `redefines:` or `subsets:` `F` (qualified, or bare and inherited);
   - one whose name equals `F`'s (redefinition by name, `ADR-SYS-FMT-001` rule 2);
   - one the usage inherits through its own `subsets:` chain (SysML §7.6.1, `vehicle1`).

   A usage that states none of these counts for no feature (open question 1). When exactly one
   composite feature of the owner's chain has a type that the usage's type is or specialises, the
   `W685`/`W686` message names that usage and the line to add (`subsets: [filter]`). A usage that
   subsets another counting usage (`g :> f1 :> filter`) is not counted again.
4. **More usages than the upper bound (`W686`, new, warning).** When the effective lower bounds
   of the usages that count for a feature add up to more than its finite upper bound, the usage is
   reported. This holds with or without `isComplete` (open question 2), because more elements
   never mend it. The message lists the counted usages and their bounds. It names those that state
   no multiplicity and so inherit the feature's own (§7.6.3), and suggests `multiplicity: "1"`.
   For references, distinct resolved targets are counted, so two declarations naming the same
   target count once. It is a warning, `--deny`-gateable, because subsetting usages may share
   values in SysML v2. Counting them as distinct is this format's reading, as in the §7.6.1 `truck`
   example. `W068` keeps its meaning (a redefinition only narrows) and `E686` keeps the count of
   values within one `value:`. A finding `W068` or `E686` already gives is not repeated as `W686`.
5. **Completeness reaches owned usage elements.** A usage element owned by a usage counted
   complete is itself counted complete unless it states `isComplete: false`. This is what GH #614
   did for inline entries, so `Site/pump1/f1.md` and the inline `inl` are checked alike (open
   question 7).
6. **Variability.**
   - In the base model, a usage gated by `appliesWhen:` (or by an enclosing entry or element) may
     or may not be present. For the lower bound, `W685` counts every usage that may be present. For
     the upper bound, `W686` counts only usages present in every product. The base model then
     reports nothing that a product does not have.
   - Under `--config`/`--all-configs`, the projected model is checked exactly, as today.
   - When the redefined feature is a gated alternative group whose alternatives disagree on the
     multiplicity, the bound is unknown in the base model and is checked per Configuration only
     (`ADR-SYS-USAGE-001` rule 10).
   - Whether `feature-check --deep` should compute the largest number of usages present together
     over valid configurations is open question 4.
7. **Origins, libraries, performance.** As `ADR-SYS-USAGE-001` rule 10: the rules apply to
   elements of every origin, a feature or type that does not resolve is not counted (`E111`,
   `E112`, `E113` and `E512` report it), and the effective multiplicity is cached per
   `(owner, feature)`. `W686` runs only for usages that own or inherit a counting usage, so a model
   with none pays nothing. Target: at most 2% added to `validate` on `model/` and `model_gti`.

## Consequences

- A configuration model can state "a pump names its supply" and "a pump has one or two filters"
  and have both checked. The usage's one `W685` lists every gap: attributes, references and
  part/item/port counts.
- An owned usage counts only when it says which feature it fills. A directory of small files must
  add `subsets: [<feature>]` (or name the file after the feature) to each such file. The finding
  names the file and the line.
- Compatibility (prototype): no corpus root sets `isComplete:`, so rules 1, 2 and 5 add nothing.
  `W686` adds nothing on all 31 roots under rule 3. With a specialising type match it would add
  one false positive in `model_auto`.
- New code `W686`. `W685`'s message and catalogue rows widen. Each needs the spec (§3.2
  `isComplete`, §3.4, §8.5.4, §11.12), the validation catalogue (`prompts/spec/validation.md`,
  `docs/validation/rules.md`), `syscribe explain W686`, `syscribe help isComplete`, the authoring
  prompt and a `template` note (discoverability checklist).
- After acceptance, `ADR-SYS-USAGE-001` gets a pointer addendum. Its rule 8 sentence "No
  `subsets:` count check is added" is narrowed by rule 4 of this ADR.

## Alternatives considered

- **Count type-only owned usages by a type match** (the issue's suggestion). This is the most
  convenient form for directories of small files. But SysML v2 never infers subsetting from a type.
  `export-sysml` would write `part f1 : Filter;`, which counts for nothing in any other tool. In
  `model_auto` a specialising match counts two unrelated sensors as speed sensors. An exact match
  matches nothing in the corpus. Kept as open question 1, option (a).
- **Make every owned usage count as one, whatever it inherits.** This is simpler to explain, but it
  contradicts §7.6.3: `f1 :> wheels` with no multiplicity has `wheels`' multiplicity in every SysML
  v2 tool. Open question 3.
- **An error for excess, like Cameo's `SlotMult1`.** Slots are instance values, distinct by
  construction. Subsetting usages are not (KerML), so an error would reject models that SysML v2
  accepts.
- **A separate code for missing references and parts.** One `W685` per usage keeps "this usage is
  not complete" in one finding that an agent fixes in one pass. Open question 3 covers the code
  split.
- **Do nothing for excess without `isComplete`.** More usages than allowed is never repaired by
  adding more, and it is silent today. The corpus has no case, so the warning costs nothing.

## Open questions

1. **Type-only owned usages.** How does an owned usage that states neither `subsets:` nor
   `redefines:` and whose name is no feature's count?
   - (a) It counts for the one composite feature whose type it has exactly (no specialisation),
     when exactly one feature matches. Otherwise it counts for none.
   - (b) As (a), but a specialising type also matches.
   - (c) It counts for nothing. The `W685`/`W686` message names the candidate feature and the
     `subsets:` line to add.
   - (d) As (a), plus an advisory warning (`W687`) asking for the explicit `subsets:`, so that
     `export-sysml` keeps the meaning.

   *Recommended: (c).* It is SysML v2's reading. The fix is one line that the message spells out.
   The corpus has no case of (a), and (b) gives a false positive on `model_auto`. If the owner
   prefers (a), then `export-sysml` must write the implied `:> filter`, so that the model means the
   same thing in other tools, and the ADR must say so.
2. **Excess without `isComplete`.**
   - (a) A warning `W686` everywhere, `--deny`-gateable.
   - (b) A warning only for usages counted complete.
   - (c) An error everywhere.

   *Recommended: (a).* More usages never mend it and the corpus has none. It is not an error,
   because SysML v2 lets subsetting usages share values.
3. **Codes.**
   - (a) Extend `W685` with missing references and part/item/port shortfalls; new `W686` for
     excess.
   - (b) New `W686` for missing references and parts, new `W687` for excess. `W685` stays
     attributes-only.
   - (c) Extend `W068` to cover excess.

   *Recommended: (a).* One finding per incomplete usage, as `REQ-TRS-USAGE-009` already does.
   `W068` is about narrowing a redefinition, not about counting usages. (b) is the option if the
   owner wants to gate references and parts separately from attributes.
4. **Gated usages under variability.**
   - (a) In the base model, count a gated usage for the lower bound and not for the upper bound. Be
     exact per Configuration (`--config`/`--all-configs`).
   - (b) Check counts per Configuration only.
   - (c) As (a), plus a SAT query in `feature-check --deep` for the largest number of usages
     present together over all valid configurations, and the smallest.

   *Recommended: (a)*, with (c) as a later issue. (a) never reports something that no product has.
   (c) is exact but needs the solver on every count.
5. **What a reference target is.**
   - (a) `value:` only (feature-value binding, §7.13.4).
   - (b) `value:` and `references:`.
   - (c) (b), plus a `subsets:` that names a usage outside the owner's own features.
   - (d) (c), and a target inherited along the usage's `subsets:`/`typedBy:` chain or as a
     `default:` counts too.

   *Recommended: (d).* An inherited binding is a binding in SysML v2, as for attributes, which
   `given` already accepts. `subsets:` names the usage the reference is drawn from, and `W684`
   already checks its type. Each declaration counts its distinct resolved targets.
6. **Which composite features need explicit usages.**
   - (a) Every inherited part, item and port with a lower bound of at least 1 (the issue's
     reading).
   - (b) Parts and items only: an inherited port exists by inheritance.
   - (c) Every kind, except a feature the definition already fixes: a fixed multiplicity
     (`n..n`) and a type that leaves nothing open by these same rules.

   *Recommended: (c).* A count range is a choice the configuration makes. So is a mandatory
   attribute of the part's type. An inherited `canIn [1] : CanPort` with nothing to set is no gap,
   and (a) would ask every complete usage to restate every port. The issue's `filter [1..2]` is
   still reported.
7. **Completeness of owned usage elements.**
   - (a) A usage element owned by a complete usage is complete unless it states
     `isComplete: false` (rule 5).
   - (b) Only `isComplete:` on the element or on an enclosing package (today).

   *Recommended: (a).* GH #614 made inline entries deep. An owned file and an inline entry are the
   same usage in SysML v2, so they should be checked alike.
8. **Contribution of a usage with no multiplicity of its own.**
   - (a) Its §7.6.3 effective lower bound (`f1 :> filter [1..2]` contributes 1, `w :> wheels [4]`
     contributes 4). The `W686` message suggests `multiplicity: "1"`.
   - (b) Always 1.

   *Recommended: (a).* It is what every SysML v2 tool reads, and it gives the issue's three-filter
   case. (b) makes `export-sysml` output mean something else elsewhere.

## Sources

- OMG SysML v2.0 Part 1 (`temp/sysml2_spec.pdf`): §7.6.1 Definition and Usage Overview
  (multiplicity, referential and composite, specialization, the `wheels`/`truck` and `vehicle1`
  examples), §7.6.3 Usages (default multiplicity), §7.13.2 cross features, §7.13.4 Feature
  Values, §7.17.2 parameters, §8.3.11.3 `checkPartUsageSubpartSpecialization`, §8.3.9.3
  `checkOccurrenceDefinitionMultiplicitySpecialization`.
- Dassault Systèmes, MagicDraw 2024x documentation, UML completeness constraints, Slot
  multiplicity 2: https://docs.nomagic.com/x/jRImC (suite index https://docs.nomagic.com/x/XRImC).
- L. Bajczi, Á. L. Tóth, "Pattern-Based Validation of SysML v2 Models with Refinery", Zenodo,
  2026, doi:10.5281/zenodo.19297800 (pattern `P3.pat`).
- SysML v2 Pilot Implementation releases:
  https://github.com/Systems-Modeling/SysML-v2-Pilot-Implementation/releases
