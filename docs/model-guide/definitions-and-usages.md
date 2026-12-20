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
- **Nested entries.** An entry inside another entry's `features:` is checked too, and redefines by name a feature
  of the type of the entry that holds it. A finding names it by its path (`nest.inner`).
- **Every origin.** The checks run on elements from stdio plugins, annotated source and `.sysml` submodels as
  well as on Markdown files.
- **Unresolved names.** When the type or the redefined feature does not resolve, the value is not checked;
  `E111`/`E113` report the name.

## Variants

A value bound to a feature parameter (`value: "{{Features::Inv.mode}}"`) is checked per product, under
`validate --config <CONF>` and `--all-configs`, on the substituted value. A `features:` list may hold gated
alternatives (`appliesWhen:`, see [Variability](variability.md#bound-values)): each is checked on its own, and a
usage inherits a type from a gated group only when every alternative agrees on it; otherwise its value is checked
per Configuration, where one alternative remains.

## Related commands

- `syscribe explain E684` (or any of the codes above) — what a finding means.
- `syscribe help Part` — the `features:` entry rules.
- `syscribe -m model/ show <usage>` — the entry's type, marked "(inherited from …)".
