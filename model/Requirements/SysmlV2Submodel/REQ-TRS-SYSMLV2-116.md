---
type: Requirement
id: REQ-TRS-SYSMLV2-116
name: "Attribute multiplicities, attribute and item body members, enumeration literal values and enumeration metadata are read, or counted"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - ingestion
---

Ingestion of a `sysmlSubmodel` package shall read each of the following into the Syscribe field
named, such that `export-sysml` writes it back as text that ingestion reads to the same elements and
fields, and shall count in `W543`, under the kind named, what has no field; nothing shall be lost
without a finding (GitHub #602):

1. **Multiplicity.** The multiplicity of an `attribute` usage, a keyword-less feature and an `enum`
   usage shall be its `multiplicity:`, and the `ordered` and `nonunique` keywords of an `attribute`,
   `part` or `port` usage or a keyword-less feature its `isOrdered: true` and `isNonunique: true`. A
   bracket after a literal value stays its unit (`REQ-TRS-SYSMLV2-055`). The `abstract`, `derived`,
   `constant` and `ref` keywords and the short name of an `attribute` usage shall be its
   `isAbstract`, `isDerived`, `isConstant`, `isReference` and `shortName`; an `end` attribute or
   `end enum` usage shall be counted as `end feature`.
2. **Values.** A feature value that is not a literal shall be its `value:` as the expression text
   (`Mode::off`, `a.b`, `n * 2`) when `export-sysml` writes that text back as an expression; a bare
   name or an expression with no text form shall be counted as `value expression`. `:=`,
   `default =` and `default :=` shall be its `valueKind:` (`initial`, `default-bound`,
   `default-initial`).
3. **Attribute and item bodies.** The usages declared in the body of an `attribute def`, an
   `attribute` usage, an `item` usage and an `enum` usage shall be that element's children, as those
   of an `item def` are; a member of such a body with no target (`connect`, `bind`, `succession`, a
   KerML declaration, an unsupported member, …) shall be counted under its own kind.
4. **Enumeration literals.** Each literal of an `enum def` shall be a `values:` entry (§8.5.2) with
   `name`, and `value`, `unit` and `valueKind` for a value (`low = 0.25 [SI::m];`), and `metadata` for
   its `#T` prefixes and the `@T { … }` applications in its body, each `type` resolved as an element's
   metadata is (`REQ-TRS-SYSMLV2-087`). A typing, multiplicity, subsetting, redefinition, short name,
   doc or other body member of a literal shall be counted as `enumeration literal member`.
5. **Enumeration doc and metadata.** The `doc` and the `@T { … }` applications in the body of an
   `enum def` shall be its doc and `metadata:` entries.
6. **String escapes.** A string literal shall be read with every KerML escape decoded (`\"`, `\'`,
   `\\`, `\n`, `\t`, `\r`, `\b`, `\f`), wherever ingestion reads one as a value or a tagged value.

`sysml-v2-parser` 0.62.0 drops the multiplicity of an `enum` usage written after its typing
(`enum e : T [0..2];`) with no diagnostic; the equivalent `enum e [0..2] : T;` is read.
