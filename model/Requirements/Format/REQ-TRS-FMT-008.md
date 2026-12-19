---
type: Requirement
id: REQ-TRS-FMT-008
name: "A redefines: reference resolves among the features the owner inherits, never the redefining feature"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - schema
---

A `redefines:` reference shall resolve to a feature that the owner of the redefining feature
inherits through its `supertype:`, `typedBy:` or `subsets:`, transitively. The owner is the element
that carries the `features:` entry, or the parent of a usage element whose own frontmatter carries
`redefines:`.

1. A reference shall never resolve to the redefining feature itself, nor to another feature that
   the owner itself declares (a `features:` entry or an owned usage element).
2. `redefines: A::x` shall look `x` up among the features of `A`, declared or inherited. When `A`
   is the owner, only the features the owner inherits count. `A` may name one of the owner's
   bases, at any depth, by its basic name.
3. A bare `redefines: x` shall look `x` up among the features the owner inherits.
4. A reference that names no such feature shall be error `E113` (`E512` in a `[repos]` model),
   on a `features:` entry and on an element-level `redefines:` alike.
   The message shall list the features the reference may name: those of `A` for `A::x`, otherwise
   those the owner inherits. They shall be ordered by edit distance to the written name, closest
   first, and capped at eight, followed by "and N more" when more remain.
5. A feature redefined along a specialization chain shall resolve: a feature that a supertype
   itself redefines is a feature of that supertype.
6. Where the inherited features cannot be listed, the reference shall be accepted: a library or
   unresolved base, or an owner with no base whose kind has an implicit library supertype that
   declares features (§11.4). A part, item, attribute or port with no base, and a package, inherit
   nothing.

## Rationale

GH #598: a `features:` entry whose name was misspelt, with the same misspelling as the last segment
of its `redefines:`, validated clean, because the last segment was looked up among the owner's own
features and found the entry itself. A misspelt configuration parameter then passed silently.
