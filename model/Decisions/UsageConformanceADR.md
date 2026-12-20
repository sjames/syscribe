---
type: ADR
id: ADR-SYS-USAGE-001
name: "A usage is checked against its definition: values take the type of the feature they redefine, and enumeration, reference, multiplicity, variation and feature-metadata rules follow"
status: proposed
tags:
  - format
  - data-types
  - references
  - attributes
---

## Context

GH #599 was reported against 0.66.0 by an agent writing a trial AUTOSAR ECU configuration model:
one definition per container, and usages that redefine its parameters. The agent did not check
each claim by hand. The facts below were checked on main at ce2cf33d with a scratch model:
`Types::Int0To255` (`range: "0..255"`), the enumerations `Crc8Mode`/`Crc16Mode`, and an
`Ecu::PduDef` with a ranged `length`, an enumeration-typed `crc`, a `ref` to a `CanController`,
a mandatory `mand` and `two [2]` parts. It also has usages of `PduDef` that redefine those
features. The counts come from a Python prototype run over `syscribe export --ndjson` of 31 model
roots (see Compatibility).

**What already works.**

- `E682` checks a `value:` against the `range:`/`pattern:` of the `AttributeDef` that types the
  feature. A fully qualified name or a unique basic name resolves the type (`typedBy: Types::Int0To255` →
  `E682 ... outside the range 0..255`).
- `E124` checks that `Enum::lit` names a literal of `Enum`.
- `E123` checks that a usage is typed by a definition of the right kind.
- `W068` checks that a redefinition only narrows the multiplicity it redefines.
- `W069` checks that a type restated on a redefining entry specialises the redefined feature's type.
- `E113` resolves `redefines:` among inherited features only (#598).
- `E317`/`W045` check an element-level `metadata:` application and its tagged values.
- `E121` checks that a variant is owned by a variation.

**What is silently accepted (each verified).**

1. *A value does not take the type of the feature it redefines (claim 3).* Neither
   `{name: length, redefines: PduDef::length, value: 300}` nor a usage element `MyPdu3/length.md`
   with `redefines: [PduDef::length]` and `value: 400` raises anything. `E682` reads only the
   entry's own `typedBy`/`type`. So every check of a value against its type needs the type
   repeated.
2. *A type named relative to the owner's package is resolved but not applied (claim 5).* In
   `Ecu::MyPdu4`, `typedBy: Sub::Small` (meaning `Ecu::Sub::Small`, `range: "0..9"`) passes
   `E111` but `value: 50` raises nothing. `typedBy: Small` and `typedBy: Ecu::Sub::Small` both
   raise `E682`. `data_types::check` uses `Resolver::resolve_ref` while `E111` uses
   `resolve_scoped_ref`. This is a bug that needs no decision.
3. *An enumeration value is not compared with the feature's type (claim 4).*
   `value: Types::Crc8Mode::CRC_8_TABLE` on a feature typed `Crc16Mode` is accepted, because
   `E124` only checks that the literal exists in the enumeration it names. A bare
   `value: CRC_8_TABLE` on a `Crc16Mode` feature is not checked at all.
4. *A reference value is checked neither for existence nor for type (claim 2).* The issue says the
   target is checked for existence; it is not. `{name: ctrl, redefines: RefHolder::ctrl, value: Ecu::DoesNotExist}`
   raises nothing. `value: Ecu::MyPdu` (a `PduDef` usage) on a `ref` typed `CanController` raises
   nothing, inline or as a usage element. A `subsets:` whose type is unrelated to the subsetted
   feature's type (`ctrl2 : PduDef subsets ctrl : CanController`) raises nothing either.
   Also, an inline `{type: Attribute, isReference: true, typedBy: <PartDef>}` raises `E123`,
   although the same usage as an element is exempt under `REQ-TRS-SYSMLV2-113`. This is an
   inconsistency that needs no decision.
5. *Multiplicity (claim 1).*
   - A `value: [1, 2, 3]` on a feature of multiplicity `"1"` is not checked for count. Under a
     ranged type it raises a garbled `E682` ("is bound to , which is not a number"), because a
     list is read as one scalar. That is a bug.
   - Three part usages `w1..w3 [1]` subsetting `two [2]` raise nothing.
   - A usage that gives no value for an inherited mandatory attribute raises nothing.
6. *`range:` on a `features:` entry and nested features (claim 7).*
   - `{name: rangedHere, range: "0..10", value: 20}` is accepted. `range` is a known entry key
     (used by `MetadataDef`/`FeatureDef` declarations), so not even `W047` fires.
   - A nested entry `nest.inner` typed `Int0To255` with `value: 999` is not checked: `E682` reads
     only the top level of `features:`.
7. *Stereotypes on features (claim 6).* `metadata: [{type: Meta::Nope}]` on a `features:` entry
   raises nothing; on an element it is `E317`. An undeclared tagged value on an entry is not
   `W045`. `meta` counts element-level applications only.
8. *Choices (claim 8).* `isVariation`/`isVariant` exist only on element files (`isVariation` is not
   a `features:` entry key) and only `E121` is checked. Nothing is checked in any of these cases:
   - a non-variant usage owned by a variation;
   - a variation definition specialising another variation;
   - a usage that redefines a variation usage with something that is none of its variants (only
     the warning `W069` when the type is unrelated).
9. *Binding time of a value (claim 9).* No rule ties a value's variation to binding-time stages.
   `bindingTime:` exists on feature parameters (`ADR-SYS-BT-001`), not on a `features:` entry. Gated
   alternatives (`ADR-SYS-VARVAL-001`) carry no stage.

**The SysML v2 rules.**

- *Typing (KerML Feature).* A feature's types include the types of the features it subsets and
  redefines, and redefinition is a kind of subsetting (SysML v2 Part 1 §7.6 "Specialization").
  A redefining usage therefore has the redefined usage's type, whether or not it restates it.
- *Feature values (§7.13, KerML FeatureValue).* `= v` binds the feature to the value of `v`, so
  `v` must be a value of the feature's type and its number of values must be within the
  feature's multiplicity (§7.6, "the allowed number of values it may have").
- *Enumerations (§7.8).* "An enumeration usage is restricted to only the set of enumerated values
  specified in its definition … Even if the attribute usage is not syntactically an enumeration
  usage, it is still semantically restricted to take on only the values allowed by its enumeration
  definition." An enumeration definition is a variation whose variants are its literals, and it
  cannot specialise another enumeration (`E122`).
- *Multiplicity defaults (§7.6.3).* An attribute, item, part or port usage owned by a definition or
  usage, with no owned subsetting or redefinition, defaults to `[1..1]`. A usage with one inherits
  the multiplicity of what it subsets or redefines. A multiplicity constrains the instances: an
  inherited feature exists by inheritance whether or not a usage redefines it. SysML v2 therefore
  never makes "a usage omits a mandatory feature" a static error. Nor does it make "subsetting
  features whose lower bounds add up to more than the upper bound" one, since subsetting features
  may share values. The §7.6 `wheels` example only describes the intended reading.
- *References (§7.6).* A referential usage "represents a simple reference between a featuring
  instance and one or more values". Its value must be a value of its type. KerML classifiers are
  not disjoint unless declared so, so an unrelated type is not a contradiction in the formal
  semantics. It is a type error in every practical sense, the same standing as `W069`.
- *Variations (§7.6.7, §8.4.2.3).*
  - `validateDefinitionVariationMembership`/`validateUsageVariationMembership`: every owned
    member of a variation is a variant.
  - `validateDefinitionVariationSpecialization`: a variation does not specialise a variation.
  - `checkUsageVariation*Specialization`: each variant specialises its variation. This is
    implied, so a variant typed `MappingPayload` in `PayloadChoices` is also a `PayloadChoices`
    and needs no check.
  - "The allowable instances of a variation … shall be restricted to values of its owned variant
    usages", which is the "exactly one of these" the issue asks for (a variation usage of
    multiplicity 1).
- *Metadata (§7.27).* A metadata usage annotates any element, features included.
- *Binding time.* SysML v2 has none. It is this format's own axis (`ADR-SYS-BT-001`).

## Decision

1. **Effective type.** Every check of a value against its type uses the feature's *effective
   type*:
   - its own `typedBy:` (or the legacy `type:` naming a definition), resolved with the scoped
     resolver `E111` uses (fixes item 2);
   - else the effective type of the feature it redefines: explicit `redefines:`, or implicit by
     name (`ADR-SYS-FMT-001` rule 2);
   - else that of the feature it subsets.

   This applies to `features:` entries at every nesting depth, to usage elements
   (`Attribute`/`Part`/… whose own `redefines:`/`subsets:` names an inherited feature) and to
   `Attribute.value`. `E682` keeps its code and gains these values. A list value is checked
   member by member (fixes the garbled message).
2. **Enumeration values (`E684`, error).**
   - A value of a feature whose effective type is an `EnumerationDef` must be one of its literals,
     written `Enum::lit` or bare `lit`.
   - A literal of another enumeration is `E684`, naming both enumerations.
   - A bare name that is no literal is `E684`, listing the literals, closest first.
   - `E124` keeps its meaning: the literal is missing from the enumeration it names.
3. **Reference values.**
   - On a feature whose effective type is an occurrence or structure definition (`PartDef`,
     `ItemDef`, `PortDef`, `OccurrenceDef`, `ConnectionDef`, `InterfaceDef`, `ActionDef`,
     `StateDef`, …), or that is `isReference: true`, a string `value:` is a reference.
   - A reference that does not resolve is `E685`, error.
   - A reference that resolves to an element whose type neither is nor specialises the feature's
     effective type is `W684` (see question 3). This is the same standing as `W069`, which
     `W684` also extends to `subsets:`.
   - The inline `isReference: true` entry gets the `E123` exemption that a usage element already
     has.
4. **Value count (`E686`, error).** The number of values a `value:` gives must lie within the
   feature's effective multiplicity:
   - its own `multiplicity:`;
   - else the one of what it redefines or subsets;
   - else the §7.6.3 default.

   A named bound is not compared.
5. **`range:`/`pattern:` on a `features:` entry.** On an entry of any element other than a
   `MetadataDef`, `FeatureDef` or `FeatureModel` (which keep their meaning), `range:`/`pattern:`
   narrow the entry's effective type in place, like an anonymous specialising `AttributeDef`.
   - The entry's value is checked against them (`E682`).
   - They must narrow the type's own constraints (`E683`).
   - They are inherited by redefinition.

   This avoids one file per constrained type, the issue's main cost.
6. **Variations and choices.**
   - A child usage of an `isVariation: true` element that is not `isVariant: true` is `E687`.
   - A variation definition specialising a variation is `E687`.
   - A feature that redefines a variation usage must name one of its variants: `typedBy:`, or
     `subsets:` one, or a `value:` naming one. Anything else is `E688`. Choosing nothing leaves
     the choice open and is not a finding.
   - A `features:` entry may carry `isVariation: true`. Its nested `features:` are then its
     variants, implicitly `isVariant`. This writes "exactly one of these" in one file.
   - Variant type conformance is not checked: SysML v2 implies it.
7. **Metadata on features.** A `features:` entry's `metadata:` is checked as an element's
   (`E317`, `W045`, typed tagged values). `meta` counts entry applications and lists them as
   `<Owner>.<feature>` (`--json` additive `feature` field).
8. **Completeness is opt-in (`W685`).** A usage that gives no value (by redefinition, value or
   default along its chain) for an inherited attribute whose lower bound is at least 1 is not
   wrong in SysML v2. It is a check that configuration models want. Opt-in per element or per
   package (question 5). No `subsets:` count check is added.
9. **Binding time of values is out of scope.** Claim 9 is a variability question, so it goes to
   its own issue against `ADR-SYS-VARVAL-001`/`ADR-SYS-BT-001`.
10. **Where the checks run.**
    - *Variants (`--config`).* `validate --config`/`--all-configs` re-run the validator on the
      projected elements, so every check runs per product, with gated alternatives resolved and
      `{{Feature.param}}` values substituted. In the base model:
      - a bound value is skipped, as `E682` does today;
      - each gated alternative is checked on its own;
      - an effective type found through a gated group of redefined features is used only when
        every alternative agrees on it. Otherwise the value is checked per Configuration only.
    - *Origins.* The value checks (rules 1–5, 7) are semantic and run on every element, whatever
      its origin: Markdown, stdio plugin, annotated source or `.sysml` submodel. This matches
      `E682`. Findings name the element's source file. Rule 6 is a well-formedness rule.
      `E121`/`E122` check only authored Markdown today; whether rule 6 follows them is question 6.
    - *Libraries and peers.* A type, redefined feature or enumeration in a library package or a
      `[repos]` peer is used when it resolves. When it does not resolve, the value is not checked
      and `E111`/`E113`/`E512` keep reporting it.
    - *Performance.* The effective type is computed once per `(owner, feature name)` and cached
      for the validator pass, reusing `crate::redefinition` lookups. The checks add at most 5% to
      `validate` on `model/` and `model_gti`, measured with `stage_timer`.

## Consequences

- The AUTOSAR-style model writes a parameter's type once, in the definition. A usage that
  redefines it gets range, enumeration, reference and count checks without restating `typedBy:`.
  A constrained value needs no file of its own.
- Compatibility (prototype count, below): none of the 31 roots gains a finding from rules 1–7.
  Rule 8 would add 119 warnings if it were on by default, hence opt-in.
- `E682`'s scope widens without a code change. The catalogue (`prompts/spec/validation.md`,
  `docs/validation/rules.md`), spec §3.6.1/§8.5/§9.1–9.4/§11.12, `syscribe explain`, `help` and
  the authoring prompt document the new codes `E684`–`E688`, `W684`, `W685`. The discoverability
  checklist applies.

## Compatibility

Method: a Python prototype (`proto.py`, not committed) over `syscribe export --ndjson` of each
root. It approximates the resolver: id, exact qualified name, scoped walk-out, basic name. It
also approximates the redefinition lookup: explicit `A::x`/bare `x`, and implicit by name through
`supertype:`/`typedBy:`/`subsets:`. It was checked first against the scratch model, where it
reports exactly the silent cases listed in Context. The roots are `model/`, `model_gti`,
`model_auto`, `model_mg`, `model_sil` and all 26 roots under `examples/`.

| Proposed check | model | model_gti | model_auto | model_mg | model_sil | examples (26) |
|---|---|---|---|---|---|---|
| 1 inherited type → `E682` | 0 | 0 | 0 | 0 | 0 | 0 |
| 1 scoped-only type → `E682` | 0 | 0 | 0 | 0 | 0 | 0 |
| 1 nested entry → `E682` | 0 | 0 | 0 | 0 | 0 | 0 |
| 2 `E684` | 0 | 0 | 0 | 0 | 0 | 0 |
| 3 `E685` / `W684` | 0 | 0 | 0 | 0 | 0 | 0 |
| 3 `E123` removed (inline ref) | 0 | 0 | 0 | 0 | 0 | 0 |
| 4 `E686` | 0 | 0 | 0 | 0 | 0 | 0 |
| 5 entry `range:` → `E682` | 0 | 0 | 0 | 0 | 0 | 0 |
| 6 `E687` / `E688` | 0 | 0 | 0 | 0 | 0 | 0 |
| 6 variant type conformance (not adopted) | 4 | 0 | 0 | 0 | 0 | 2 (sysmlv2-submodel) |
| 7 entry `metadata:` → `E317` | 0 | 0 | 0 | 0 | 0 | 0 |
| 8 `W685` if on by default | 7 | 23 | 49 | 0 | 38 | 2 (sysmlv2-submodel) |

The corpora barely exercise values on usages. `model/` has 12 `features:` values and 2
enumerations, and `model_gti`/`model_auto` have none. So the zeros mean that nothing breaks, not
that the checks are tested. The scratch model and the trial's AUTOSAR shape are the test bed.

## Alternatives considered

- **Require `typedBy:` on every value-bearing usage (a lint).** This makes the repetition the
  issue complains about mandatory, and contradicts SysML v2's implied typing.
- **Make the completeness check unconditional.** It is not a SysML v2 rule, and it adds 119
  warnings to the existing roots.
- **A `choiceOf:` field for "exactly one of".** SysML v2 already has variation/variant, which the
  format maps. Rule 6 makes that mapping usable inline instead of adding a second construct.
- **Add only the bug fixes (items 2, 4's `E123`, 5's list message).** These are needed anyway, but
  claims 1–4 and 6–8 would stay silent.

## Open questions

1. **Scope of this ADR.** Which rules should ship, and in what order?
   - (a) Rules 1–8 in two parts, like `ADR-SYS-VARVAL-001`: part A rules 1–5, part B rules 6–8.
   - (b) Rules 1–5 only, with variations and metadata as later issues.
   - (c) Rule 1 only, plus the bug fixes.

   *Recommended: (a).* Rule 1 is what makes 2–5 useful, and 6–8 are small once the
   effective-type lookup exists.
2. **Enumeration literal mismatch severity (`E684`).**
   - (a) Error.
   - (b) Warning.

   *Recommended: (a).* SysML v2 §7.8 restricts the values to the literals without exception, as
   `E124` already treats a missing literal.
3. **Reference type mismatch severity (`W684`).**
   - (a) Warning, the same standing as `W069`, `--deny`-gateable.
   - (b) Error.
   - (c) Error for an `isReference: true` feature, warning for a composite one.

   *Recommended: (a).* KerML does not make unrelated classifiers disjoint, so it is not a formal
   contradiction, and `W069` already sets the precedent. A configuration project gates it with
   `--deny W684`. An unresolved reference is always an error (`E685`).
4. **What a reference value may name.**
   - (a) A qualified name or id of an element, resolved like `typedBy:`.
   - (b) (a) plus a feature chain `Owner::part.port` into inline features.
   - (c) Any string, with a reference recognised only when it resolves (today's export heuristic,
     `REQ-TRS-SYSMLV2-117`).

   *Recommended: (b).* Configuration models point at sub-containers. (c) cannot report a
   misspelt reference, which is the defect.
5. **How completeness (`W685`) is switched on.**
   - (a) `isIndividual: true` on the usage (the SysML v2 individual, a specific thing whose
     values are all given).
   - (b) A new `isComplete: true` field on a usage or a package `_index.md`, inherited by members.
   - (c) A `.syscribe.toml` `[usages] complete = ["<package qname>", …]` table.

   *Recommended: (b).* It is visible in the file an agent edits, it works per package for a whole
   ECU configuration, and it does not overload `isIndividual`, which has occurrence semantics.
   The finding lists every missing feature in one message.
6. **Variations in ingested SysML.**
   - (a) `E687`/`E688` only on authored Markdown.
   - (b) On every origin.

   *Recommended: (b).* `validateDefinitionVariationMembership` is a constraint of the abstract
   syntax, not of the grammar, so an ingested `.sysml` file can break it. A plugin or annotation
   has no parser of its own to catch it. `E121`/`E122` should then move to every origin too
   (`structure_checks` skips non-`.md` files today), which adds nothing on the 31 roots.
7. **Inline variations (rule 6, last bullet).**
   - (a) Allow `isVariation: true` on a `features:` entry, with nested entries as its variants.
   - (b) Keep variations to element files.

   *Recommended: (a).* "Exactly one of these" among a container's sub-containers is the AUTOSAR
   case the issue names, and (b) costs one directory per choice.
8. **Claim 9 (binding time of values).**
   - (a) A separate issue.
   - (b) A rule in this ADR, as the `bindingTime:` of a gated alternative group.

   *Recommended: (a).* It extends `ADR-SYS-VARVAL-001`/`ADR-SYS-BT-001`, not the
   usage-to-definition check.
