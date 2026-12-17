---
type: ADR
id: ADR-SYS-FMT-001
name: "A features: entry has one way to say each thing: inferred value types, redefinition by name, type: as the usage kind, checked units"
status: accepted
date: 2026-12-17
tags:
  - format
  - schema
  - agents
---

## Context

The authoring benchmark (`ADR-SYS-BENCH-001`, GH #552, runs of 2026-12-16) scored 68 models written
by agents in Syscribe Markdown against reference models. Every model was valid. The losses that are
the format's fault, rather than modelling judgement, come from places where the format accepts
several spellings for one thing, or leaves a common short form without a defined meaning:

1. **A value with no type** (GH #559). Agents write `{name: cycleTime, value: 90, unit: s}`:
   57 times in Haiku's natural-tier run. The format gives it no type. In Haiku's run, 27 typings
   were missed only because `Integer` and `Real` differed.
2. **Setting an inherited value** (GH #560). For `LfpCell :> Cell` setting `capacity`, the
   reference restated the type, Sonnet added `redefines: capacity`, and Haiku wrote only name and
   value. All three validate, and they disagree about typing and redefinition.
3. **`type:` in an entry** (GH #561). `type:` is either the usage kind (`type: Attribute` with
   `typedBy: X`) or the type (`type: ISQ::MassValue`). The agents always used the first form
   (about 190 entries per run). The references used the second form in 45% of their entries.
4. **Units** (GH #562). `unit:` is free text and never checked: `kg` and `SI::kg` both occur, and a
   typo passes. Units were the largest single loss in the SysML v2 control arm, so free-text
   units are an advantage of this format, but only if they are checked.
5. **Connection endpoints** (GH #563). `controller::rangeIn` instead of `controller.rangeIn` gave
   27 `E127` findings across 3 tasks, with a message that did not say how to fix it.

## Decision

1. **Inferred value type (additive).** A `features:` entry or `Attribute` with a `value:` and
   neither `type:` (other than a usage kind) nor `typedBy:` is typed by its value:
   - with a `unit:`, `ScalarValues::Real`;
   - otherwise by the literal: `Integer`, `Real`, `Boolean` or `String`.

   An expression value (a string that is not a literal) stays untyped. `show` and `export-sysml`
   print the inferred type, and nothing is written back to the file.
2. **Redefinition by name (changes meaning).** An entry whose name equals that of a feature the
   owner inherits (through `supertype:`, `typedBy:` or `subsets:`) redefines that feature, as
   SysML v2's `:>>` does. It inherits the redefined feature's type when it states none. An
   explicit `redefines:` is needed only when the name changes, and stating it for the same name is
   still accepted. A stated type that is not the inherited type or a specialization of it is a
   warning (the owner's choice in `PI-FMT-001#Q1`, so that no existing model starts failing).
3. **`type:` is the usage kind (changes meaning).** In a `features:` entry, `type:` names the usage
   kind (`Part`, `Port`, `Attribute`, `Item`, `Action`, …). `type: <a definition or scalar>`
   raises a warning and is still read as `typedBy:`. There is no migration command: the
   repository's own models are updated directly (`PI-FMT-001#Q1`). `type:` may be omitted when
   `typedBy:` is present: the kind is inferred from the definition's kind, using the rule `E123`
   already applies.
4. **Checked units (additive).** `SI::kg` and `kg` are the same unit, and a compound of known terms
   is known. A bare unit that is not known is a warning only when it is a near miss of a known
   unit (a likely typo), naming the nearest one; any other domain unit (`USD`, `percent`) stays
   permissive, as `REQ-TRS-LIB-002` requires. A project declares its own symbols under `[units]`
   in `.syscribe.toml`.
5. **Endpoint messages (additive).** `E127` names the element the first segment of the endpoint
   was looked up in and lists its members. A `::` between usage segments is suggested as `.`. A
   `Connection` file directly under a package is told that its endpoints resolve against the
   package, and that it belongs in the part's `connections:`.

## Consequences

Points 1, 4 and 5 are additive: no valid model changes meaning, and they are implemented under
their own derived requirements. Points 2 and 3 change how existing YAML is read and were accepted
by the owner (`PI-FMT-001#Q1`). With point 2, a same-named entry that today silently shadows an
inherited feature becomes a redefinition. With point 3, an entry written `type: <Type>` gets a
deprecation warning; the repository's own models (`model_auto`, the bench references, one qual
fixture) are rewritten to `typedBy:` in the same change, and the authoring prompt teaches the
single form.

The benchmark measures the outcome: re-running both tiers after the change should recover the
typing and redefinition losses described above, without new modelling losses.
