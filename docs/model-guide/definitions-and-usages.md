# Definitions and usages

A definition (`PartDef`, `AttributeDef`, `EnumerationDef`, …) states a feature once, with its type and
multiplicity. A usage — a part typed by that definition, or a specialization of it — gives the feature a value
by *redefining* it: an entry with the same `name` (or `redefines:` when the name changes), with no need to state
the type again. Syscribe checks every such value against the definition (GH #599, `ADR-SYS-USAGE-001`). The
format rules are spec §3.6.1 and §8.5.4.

## One definition, many configured usages

The definition carries the types; each usage only gives values:

```yaml
---
type: AttributeDef
name: Byte
range: "0..255"
---
An unsigned byte.
```

```yaml
---
type: EnumerationDef
name: CrcMode
values: [{name: CRC_TABLE}, {name: CRC_RUNTIME}]
---
How the CRC is computed.
```

```yaml
---
type: PartDef
name: Controller
---
A CAN controller.
```

```yaml
---
type: Part
name: Can0
typedBy: Controller
---
The first CAN controller.
```

```yaml
---
type: PartDef
name: PduDef
features:
  - {name: length, type: Attribute, typedBy: Byte}
  - {name: crc, type: Attribute, typedBy: CrcMode}
  - {name: controller, type: Part, isReference: true, typedBy: Controller}
  - {name: slots, type: Attribute, typedBy: Byte, multiplicity: "2..3"}
  - {name: retries, type: Attribute, typedBy: Byte, range: "0..5"}
---
A PDU as the ECU configuration describes it.
```

```yaml
---
type: Part
name: StatusPdu
typedBy: PduDef
features:
  - {name: length, value: 8}
  - {name: crc, value: CRC_TABLE}
  - {name: controller, value: Can0}
  - {name: slots, value: [1, 2]}
  - {name: retries, value: 3}
---
The status PDU.
```

`StatusPdu` states no type, yet each value is checked against the type of the feature it redefines.

## What is checked

A value is checked against its feature's **effective type**: the feature's own `typedBy:` (resolved from the
owner's package outward, like any `typedBy:`), else the effective type of the feature it redefines, else that of
the feature it `subsets:`. Multiplicity and `isReference` are inherited the same way.

| Check | Code | Example that fails |
|---|---|---|
| range and pattern of the type | `E682` | `{name: length, value: 300}` — outside `0..255` of `Byte` |
| a `range:`/`pattern:` on the entry itself, or on the entry it redefines | `E682` | `{name: retries, value: 9}` — outside `0..5` |
| an entry range wider than its type's or the redefined entry's | `E683` | `{name: retries, range: "0..10"}` |
| an enumeration value that is no literal of the feature's enumeration | `E684` | `{name: crc, value: CRC_FAST}`, or `OtherEnum::CRC_TABLE` |
| a reference that names no element | `E685` | `{name: controller, value: Can9}` |
| a reference to an element of another type, or a `subsets:` of an unrelated type | `W684` | `{name: controller, value: StatusPdu}` |
| more or fewer values than the multiplicity | `E686` | `{name: slots, value: [1, 2, 3, 4]}` |

- **Lists.** A list value is checked member by member, and the finding names the member. A scalar counts as one
  value. Without a `multiplicity:` anywhere along the chain, an attribute, item, part or port of a definition or
  usage takes exactly one value (SysML v2 §7.6.3); a named bound such as `0..n` is not compared.
- **References.** A string value of an `isReference: true` feature, or of one typed by a `PartDef`, `ItemDef`,
  `PortDef`, `ActionDef` or another occurrence or structure definition, is a reference. Write a qualified name, an
  id or a feature of an enclosing namespace, optionally followed by a feature chain into inline features
  (`Ecu::Board.bank.deep`). A unique display
  name is not enough. `W684` is a warning: gate it with `validate --deny W684`.
- **Enumerations.** Write a literal bare (`CRC_TABLE`) or qualified (`CrcMode::CRC_TABLE`). `CrcMode::NOPE`, a
  literal its own enumeration lacks, is `E124`.
- **Constrained values without a type file.** `range:` and `pattern:` on a `features:` entry narrow the entry's
  type in place, so `{name: retries, typedBy: Byte, range: "0..5"}` needs no `Retries` definition. On a
  `MetadataDef`, `FeatureDef` or `FeatureModel` they keep their meaning there.
- **A limit with one side.** Write `*` for an open end, with a round bracket: `range: "[0, *)"` (at least 0),
  `"(0, *)"` (above 0), `"(*, 85]"` (at most 85), or the short `"0..*"` and `"*..85"`. Values are checked against
  the given end only. A subtype or an entry may close the open end (`[0, 100]` under `[0, *)`), never open a closed
  one (`(*, 100]` under `[0, *)` is `E683`). `[0, *]`, `*` on both ends and `inf` are `E680` (GH #628).
- **Nested entries.** An entry inside another entry's `features:` is checked too, and redefines by name a feature
  of the type of the entry that holds it. A finding names it by its path (`nest.inner`).
- **Every origin.** The checks run on elements from stdio plugins, annotated source and `.sysml` submodels as
  well as on Markdown files.
- **Unresolved names.** When the type or the redefined feature does not resolve, the value is not checked;
  `E111`/`E113` report the name.

## Variants

A value bound to a feature parameter (`value: "{{Features::Inv.mode}}"`) is checked per product, under
`validate --config <CONF>` and `--all-configs`, on the substituted value. Plain `validate` checks its type
(`E682`, `E684`) at the value of each stored Configuration and names the Configurations that give it (GH #625). A `features:` list may hold gated
alternatives (`appliesWhen:`, see [Variability](variability.md#bound-values)): each is checked on its own, and a
usage inherits a type from a gated group only when every alternative agrees on it; otherwise its value is checked
per Configuration, where one alternative remains.

## Variations: exactly one of these

A variation (`isVariation: true`) lists the alternatives a feature may take; each alternative is a variant
(`isVariant: true`, SysML v2 §7.6.7). A variation may be a definition or usage with its own directory of variant
files (spec §9.1–§9.3), or, in one file, a `features:` entry whose nested entries are its variants:

```yaml
---
type: PartDef
name: LoRaModem
---
A LoRa modem.
```

```yaml
---
type: PartDef
name: CellModem
---
A cellular modem.
```

```yaml
---
type: PartDef
name: Radio
features:
  - name: band
    type: Part
    isVariation: true
    features:
      - {name: lora, type: Part, typedBy: LoRaModem}
      - {name: cellular, type: Part, typedBy: CellModem}
---
A radio with exactly one band.
```

```yaml
---
type: Part
name: FieldRadio
typedBy: Radio
features:
  - {name: band, value: lora}
---
The field radio uses LoRa.
```

A usage chooses a variant by redefining the variation: a `value:` naming a variant (`lora`, or a qualified
name), a `typedBy:` naming a variant's type (`{name: band, typedBy: CellModem}`), or a `subsets:` naming a variant.

| Check | Code | Example that fails |
|---|---|---|
| a usage owned by a variation that is not `isVariant: true` | `E687` | `EngineChoices/Stray.md` with no `isVariant: true` |
| a variation definition that specialises a variation | `E687` | `isVariation: true` with `supertype: EngineChoices` |
| a choice that names none of the variants | `E688` | `{name: band, value: wifi}`, or `{name: band, typedBy: WifiModem}` |

- A redefinition that makes no choice (`{name: band}`, or one restating the variation's own type) leaves the
  choice open and is not a finding.
- A variant typed by a definition unrelated to its variation is not a finding: SysML v2 makes each variant a
  specialization of its variation.
- The variation checks, and `E121`/`E122`, run on elements of every origin, `.sysml` submodels included.

## Stereotypes on features

A `features:` entry may carry `metadata:` like an element. Its applications are checked as an element's: an
unknown stereotype is `E317`, an undeclared tagged value `W045`, typed tagged values `E322`–`E327`, each naming
the entry by its path. `syscribe meta` counts them, and `meta --def <Stereotype>` lists them as
`<Owner>.<feature>`; with `--json`, `featureApplications` lists them as `{element, feature}`.

## Completeness (opt-in)

SysML v2 does not require a usage to give a value for every feature it inherits. A configuration model often
does: mark a usage `isComplete: true`, or a package `_index.md` `isComplete: true` for every usage beneath it.
Each such usage that gives no value for an inherited attribute whose lower bound is at least 1 (the default) is
one warning `W685`, listing the missing attributes. A value counts when a redefining entry or usage element gives
it, when a `value:` or `default:` along the redefinition chain gives it, or when the attribute's type has a
`default:`. `isComplete: false` on a usage opts it out of its package's marking; `isDerived: true` attributes
are not required. Gate with `validate --deny W685`.

The inline part, item and port entries of such a usage (`features:` entries of kind `Part`, `Item` or `Port`, or
typed by a part, item or port definition, at any depth) are checked the same way against the mandatory
attributes of their type (GH #614). A value is given by a nested entry of the same name (or one that `redefines:`
the attribute) or by the type, and a missing one is listed by its path in the usage:

```yaml
type: Part
name: Bus
isComplete: true
features:
  - name: rx
    type: Part
    typedBy: PduDef            # PduDef declares mandatory `length` and `id`
    features:
      - {name: length, value: 8}
# W685: usage 'Bus' ... gives no value for 1 mandatory attribute its inline entries inherit: 'rx.id' of 'PduDef'
```

### References and contained parts (GH #627)

A complete usage also names a target for every mandatory reference it inherits and has enough usages for every
mandatory part, item and port. Take a pump that names its supply and has one or two filters:

```yaml
# Defs/Pump.md
type: PartDef
name: Pump
features:
  - {name: supply, type: Part, isReference: true, typedBy: Defs::Supply, multiplicity: "1"}
  - {name: filter, type: Part, typedBy: Defs::Filter, multiplicity: "1..2"}
```

```yaml
# Site/pump1.md (Site/_index.md has isComplete: true)
type: Part
name: pump1
typedBy: Defs::Pump
# W685: usage 'Site::pump1' ... leaves 2 mandatory features it inherits open:
#   'supply' of 'Defs::Pump' (reference: 0 of 1 targets), 'filter' of 'Defs::Pump' (1..2: 0 usages)
```

- **A reference target** is a `value:` (or `references:`) on an entry or child element named after the reference,
  e.g. `features: [{name: supply, value: Site::s1}]`, or one inherited from the definition. Two declarations naming
  the same element count once.
- **A usage counts for a part feature** only when it says so: a child file `Site/pump1/f1.md` with
  `subsets: [filter]` (or `redefines: filter`, or named `filter.md`), or an entry
  `{name: f1, type: Part, typedBy: Defs::Filter, subsets: [filter]}`. A child with only `typedBy: Defs::Filter`
  counts for nothing — SysML v2 never infers subsetting from a type — and the finding names it and the line to add.
- **Each usage counts its lower bound.** With no `multiplicity:` of its own a usage takes the feature's (SysML v2
  §7.6.3): `f1 :> filter` counts 1, but `w :> wheels` under `wheels [4]` counts 4. Give each of several usages
  `multiplicity: "1"`.
- **A feature the definition fixes** — multiplicity `n..n` and a type with nothing left to set — needs no usage.
- **Child files of a complete usage are complete** too, unless they say `isComplete: false`.

More usages than a feature allows is `W686`, whether or not the usage is complete: three filters subsetting
`filter [1..2]`, or two unmarked wheels under `wheels [4]` (4 + 4 = 8). Gate it with `validate --deny W686`. In the
base model a usage gated by `appliesWhen:` counts toward the lower bound but not the upper one; `validate --config`
and `--all-configs` count each product exactly.

## Related commands

- `syscribe explain E684` (or any of the codes above, `E687`, `E688`, `W685`, `W686`) — what a finding means.
- `syscribe help Part` — the `features:` entry rules.
- `syscribe -m model/ show <usage>` — the entry's type, marked "(inherited from …)".
