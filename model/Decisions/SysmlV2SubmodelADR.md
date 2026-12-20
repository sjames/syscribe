---
type: ADR
id: ADR-SYS-SYSMLV2-001
name: "Native SysML v2/KerML submodel ingestion: in-process sysml-v2-parser, not a WASM plugin"
status: accepted
tags:
  - sysmlv2
  - interop
  - traceability
amendments:
  - date: 2026-12-17
    by: sjames
    reason: Records the migration to sysml-v2-parser 0.62.0 (owner request) and its parser-driven differences; no decision changed
    kind: clarification
  - date: 2026-12-17
    by: claude
    reason: 'Records the GH #572 export forms for operation calls, after:, timeout: and loops (REQ-TRS-SYSMLV2-109); widens the @SyscribeStep keys, no earlier decision reversed'
    kind: clarification
  - date: 2026-12-17
    by: claude
    reason: 'Records the GH #577 mappings of body members sysml-v2-parser 0.62 parses (REQ-TRS-SYSMLV2-110) and the kinds counted in W543; no earlier decision reversed'
    kind: clarification
  - date: 2026-12-17
    by: claude
    reason: 'Records the GH #580 owner decisions (an issue reference does not resolve as an amendment ref): reference/cross subsetting become the references:/crosses: usage fields (REQ-TRS-SYSMLV2-111) and loopKind: loop is native (REQ-TRS-FMT-006); allocation end names and n-ary allocations stay counted'
    kind: clarification
  - date: 2026-12-17
    by: claude
    reason: 'Records the GH #581 mappings of constraint, calc, requirement and action body members (REQ-TRS-SYSMLV2-112), the export fixes they needed and the kinds still counted in W543; no earlier decision reversed'
    kind: clarification
  - date: 2026-12-17
    by: claude
    reason: 'Records the GH #581 part 2 owner decisions Q1-Q3: kindless ref as an isReference Attribute, the ActionDef action-flow fields on case types (REQ-TRS-FMT-007), anonymous requires/assume entries (REQ-TRS-SYSMLV2-113); no earlier decision reversed'
    kind: clarification
  - date: 2026-12-18
    by: claude
    reason: 'Records the GH #579 export forms for executable transition fields (REQ-TRS-SYSMLV2-114); @SyscribeStep also in a transition body, no earlier decision reversed'
    kind: clarification
  - date: 2026-12-18
    by: sjames
    reason: 'Records the GH #579 owner decisions: a feature-parameter placeholder in a guard or after: exports as the feature reference Features::P.x with the authored text in @SyscribeStep, the ratchet is a plain budget 0 over model_gti; the internal-transition stand-in is kept; StateDef variables: export as attribute usages marked @SyscribeStep variable = ''true'' (read back as variables: only when marked) and initialEffect: as @SyscribeStep initialEffect beside the initial then, since SysML v2 has no effect on the initial transition (REQ-TRS-SYSMLV2-114, REQ-TRS-SYSMLV2-115); no earlier decision reversed'
    kind: clarification
  - date: 2026-12-18
    by: sjames
    reason: 'ActionDef and Action variables: export as marked attribute usages like StateDef variables, instead of being reported dropped (owner decision, GH #582).'
    kind: clarification
  - date: 2026-12-20
    by: sjames
    reason: 'A bare variant naming a sibling usage now marks it isVariant; only a dangling or qualified one, or its body, is counted (GH #613).'
    kind: clarification
---

## Context

`ADR-SYS-PLUGIN-001` already anticipated SysMLv2 as the flagship example of a foreign modeling
methodology living inside a Syscribe model tree, and `examples/wasm-plugins/sysmlv2-toy/` is a toy
TypeScript/WASM parser built against that exact alias. That precedent proves the *shape* of the
problem — a subtree authored in another notation, parsed into origin-agnostic `RawElement`s,
merged into the graph so every cross-reference kind (`derivedFrom:`, `satisfies:`, `verifies:`,
`Allocation`) can target it exactly like a hand-authored element — but real, full-grammar SysML v2
support does not fit the *mechanism* built for that precedent.

Two Rust crates from the `elan8/spec42` project were evaluated:

- `spec42` itself: a monorepo (VS Code extension, LSP, CLI) with a full semantic engine —
  import/inheritance resolution, the bundled OMG standard library — but its internal crates
  (`sysml_model`, `sysml_diagnostics`, `language_service`) are not published individually, its
  CLI's JSON output is an undocumented, pre-1.0 (v0.49.0), fast-moving contract, and it bundles the
  OMG SysML standard library under LGPL v3.0 terms.
- `sysml-v2-parser`: a standalone, MIT-licensed, crates.io-published (55 versions) crate that
  `spec42` itself depends on. It parses SysML v2 and KerML textual notation to an AST
  (`parse(input) -> Result<RootNamespace, ParseError>`) with source spans, but does no cross-file
  import/inheritance resolution and has no standard library or serializer — AST-only, one file at
  a time.

The scope actually needed — read-only ingestion plus three specific cross-reference directions
(SysMLv2 → Syscribe `Requirement`, Syscribe `TestCase` → SysMLv2 element, SysMLv2 variation point →
Syscribe `FeatureDef`) — resolves entirely through Syscribe's own qname/id index, not through SysML
v2 semantic legality (type-checking, multiplicity, standard-library-aware inheritance). None of
that requires spec42's semantic engine.

## Decision

A package `_index.md` may declare `sysmlSubmodel: true`. Every `.sysml`/`.kerml` file anywhere in
that directory's subtree is parsed in-process via `sysml-v2-parser`, merged across files that
declare pieces of the same SysML v2 package, and injected into the graph as ordinary `RawElement`s
— qname `<owning Syscribe package qname>::<SysML v2 fully-qualified name>` — through a dedicated
module invoked directly from `walker::walk_model`, the same injection point the FMEA/TARA
row-explosion passes and the WASM-plugin merge already use.

Four sub-decisions, each with a rejected alternative:

1. **A dedicated native subsystem, not a third `[plugins.<alias>]` engine variant.** Routing this
   through the existing `foreignFormat:`/`[plugins.<alias>]` mechanism was considered — literally
   adding a `native = "sysmlv2"` alternative to `wasm = "..."` in `PluginEntry`. *Rejected:* the
   trust models are fundamentally different. `[plugins.*]`'s `timeout_ms`/`memory_max_bytes` and
   the whole sandboxing apparatus exist because a plugin is arbitrary third-party WASM code that
   can hang or misbehave; `sysml-v2-parser` is a trusted, non-executing, compile-time Rust
   dependency with neither failure mode. Forcing it through that abstraction would carry
   meaningless config fields and mislabel a core, always-available capability as a "plugin." The
   marker is a plain `sysmlSubmodel: true` boolean instead of `foreignFormat: <alias>` — there is
   exactly one built-in engine, so the alias indirection (which exists to let multiple named
   third-party engines coexist) buys nothing here.
2. **AST-only `sysml-v2-parser`, not spec42's semantic engine.** *Rejected:* shelling out to the
   `spec42` CLI, which would gain import/inheritance resolution and the standard library "for
   free" but adds an external-binary runtime dependency, rides an undocumented pre-1.0 JSON
   contract, and indirectly bundles LGPL-licensed standard-library data. The three cross-reference
   directions this feature exists to serve don't need that semantic engine — they resolve through
   Syscribe's own resolver, not SysML v2 static semantics.
3. **Full SysML v2 grammar parsing, narrow element-kind mapping.** The parser handles all ~640
   textual productions regardless of scope, so nothing about coverage constrains parsing itself.
   *Rejected:* mapping every construct into a first-class `RawElement` up front. Behavior bodies,
   `analysis`/`case`/`verification def`, `calc`/`constraint` are counted/named for browsing but not
   deeply modeled in this phase — an open-ended mapping surface with no natural stopping point,
   versus a fixed set matched to what the three link directions and reasonable structural browsing
   actually require (`REQ-TRS-SYSMLV2-007`).
4. **Cross-boundary links reuse SysML v2's own vocabulary, not a Syscribe-invented syntax.**
   `satisfy`/`verify` (targeting a `Requirement` by id — quoted, since `REQ-*` ids contain hyphens —
   or qname) and a `@SyscribeFeature { featureId = '...' }` metadata annotation (targeting a
   `FeatureDef`, since feature-model/SAT semantics have no SysML v2 equivalent) are both real,
   standards-parseable AST nodes. *Rejected:* a comment-based directive convention for either
   direction — fragile (no structural guarantee it parses, easy to typo silently), and it would
   make the `.sysml` source less portable to real SysML v2 tooling than using the language's own
   constructs.

## Rationale

- **Why not just extend the plugin abstraction, since it already exists and already named
  SysMLv2 as the example?** Naming it as an example didn't commit the mechanism to it. The
  sandboxing machinery is the expensive, purpose-built part of `ADR-SYS-PLUGIN-001`, and none of
  it applies to a compile-time Rust dependency — carrying it forward would be cargo-culting
  ceremony, not architecture.
- **Why is AST-only sufficient for a "validator"?** Because the validation this feature commits to
  is structural well-formedness and referential integrity (can every cross-boundary reference be
  resolved?), not SysML v2 static semantic legality (is this a well-typed model per the OMG
  spec?). The latter stays `spec42`'s job, run separately, exactly as PlantUML rendering today
  stays an optional external tool rather than something Syscribe reimplements.
- **Why a separate error/warning code range from the WASM-plugin family?** `E530`–`E532`/
  `W530`–`W534` are documented as plugin-execution codes. Reusing them here would misattribute a
  native-parser failure as a plugin failure to anyone grepping a validation report.

## Consequences

- A model with no `sysmlSubmodel: true` package is completely unaffected.
- A `.sysml`/`.kerml` parse failure degrades to zero elements from that file plus a warning,
  never aborting the rest of `validate` — the same graceful-degradation posture multi-repo's
  `RefState::Unknown` and the WASM-plugin path already established (`REQ-TRS-SYSMLV2-006`).
- `examples/wasm-plugins/sysmlv2-toy/` now collides in name with a real, differently-mechanized
  feature; it should be renamed (e.g. to a made-up toy format name) once this ships, so the
  repository doesn't have two things called "sysmlv2" built two different ways.
- **Explicitly out of scope**, tracked as follow-on if a concrete need arises: a writer/serializer
  back into `.sysml`/`.kerml` text, two-way round-trip authoring, and full SysML v2 static semantic
  validation (type-checking, multiplicity legality, standard-library-aware inheritance).

## Addendum: `@Syscribe*` fixed-field metadata annotations (`REQ-TRS-SYSMLV2-008`)

Sub-decision 3 above deliberately drew the mapped-element-kind boundary narrow; this addendum
draws an analogous boundary for a different axis — the *fields* a mapped `part def`/`part` can
carry, not which element kinds get mapped at all.

- **A fixed, named annotation per field group, not a generic `@Syscribe*` → `custom_fields:`
  passthrough.** Rejected for the same reason sub-decision 3 rejected open-ended element mapping:
  an unbounded surface with no natural stopping point, versus four names
  (`@SyscribeDomain`/`@SyscribeIntegrity`/`@SyscribeShortName`/`@SyscribeImplementedBy`) matched
  to exactly the fields real safety-relevant architecture authoring needs and nothing else. Growing
  this set later is expected to extend the fixed list, not replace the principle.
- **`@SyscribeIntegrity` bundles `asil`/`sil`/`pl` into one annotation name, not three.** These
  three fields are mutually-exclusive alternatives on a native element already (ISO 26262 vs. IEC
  61508 vs. ISO 13849-1 integrity scales) — one annotation with three optional keys mirrors that
  relationship directly, and lets the pre-existing `silLevel`/`asilLevel` mutual-exclusion warning
  (`W006`) do the "don't set more than one" enforcement with zero new validation code, rather than
  inventing a parallel check for the SysMLv2-originated path.
- **Lift-only: no new validation, no origin-aware branching.** Every field this addendum lifts —
  `domain:`, `asilLevel:`/`silLevel:`/`plLevel:`, `shortName:`, `implementedBy:` — already exists
  on `RawFrontmatter`. The mapper's entire job is writing the same field a hand-authored `.md` file
  would; the validator needs no changes at all, exactly like `@SyscribeFeature` → `appliesWhen:`
  needed none of the feature-model/SAT engine. This is a claim about the mapper, not a claim that
  every lifted field is fully validated on a `PartDef`/`Part` today — a review caught an
  overstatement in an earlier draft, which listed `W701` (`Requirement`-scoped) and `E837`
  (`SafetyGoal`-scoped) as "reused" against `asilLevel:`/`plLevel:` on a `PartDef`, where neither
  actually fires. Both gaps are pre-existing and identical for a hand-authored `PartDef` — this
  addendum doesn't introduce or worsen them — but the requirement's validation-reuse table
  (`REQ-TRS-SYSMLV2-008`) is corrected to say so exactly, rather than aspirationally.

## Addendum: connection-endpoint qualification (`REQ-TRS-SYSMLV2-010`)

`REQ-TRS-SYSMLV2-010`'s originating issue proposed lifting `connect a.x to b.y;` endpoints
verbatim into a `connections:` entry — `{from: "a.x", to: "b.y"}`, textually identical to what a
hand-author might type. Investigation before implementing (and a second round after the first
fix's own empirical check surfaced a further gap) found this doesn't work, and explains why the
implementation instead writes a qualified, head-only qname.

- **Round 1 — empirically confirmed a literal chain never resolves at all.** A hand-authored
  `PartDef` with `connections: [{from: "a.p1", to: "b.p1"}]` and no `features:` entry produces
  **zero** `n2`/`connectivity` edges. `graph.rs::build_graph`'s `resolve_endpoint` (its own code
  comment: "NOTE (deferred, issue #26 MVP): edges carry `kind` only") resolves a chain exactly two
  ways: an exact match against *this element's own* `features:` list (`{name: <head>, typedBy:
  <Type>}` — head only, matched to the *type*, everything past the first `.` discarded), or the
  whole chain treated as an exact qname/id/display-name. A SysMLv2-synthesized `part def`/`part`
  never populates `features:` (its subparts are separate synthesized child elements,
  `REQ-TRS-SYSMLV2-002`'s existing mapping), and a bare `"a.p1"` string is never anyone's exact
  qname (real qnames join with `::`). Literal transcription would satisfy the letter of "lift the
  endpoints" while producing a `connections:` field that looks complete but is functionally inert
  — exactly the kind of gap this session's review passes on `#92`/`#94` kept catching, caught here
  proactively during design instead of after.
- **Round 1's first fix — full-chain qualification — was itself still wrong, caught by the same
  discipline before it shipped.** The first attempt rewrote the *whole* chain, `.`→`::`, prefixed
  with the owning qname (`a.p1` → `Holder::a::p1`), reasoning that a subpart usage's qname is
  always `<owning qname>::<its name>`. True for the head (`Holder::a` always exists), but `p1` is
  overwhelmingly a port *inherited* from `a`'s type (`Ecu`) rather than redeclared on the usage —
  and this module does no inheritance resolution (sub-decision 2 above), so `Holder::a::p1` isn't
  actually a synthesized element in the common case either. A second empirical check (fixture +
  `n2`, deliberately re-run after the "fix" rather than trusted on reasoning alone) confirmed this
  produced the same zero-edges outcome as round 1, just via a different, more-qualified-looking
  string.
- **Final fix: qualify to the head segment only** (`<owning qname>::<head>`, e.g. `a.p1` →
  `Holder::a`) — matching this same connection graph's own existing precedent for
  `features:`-declared endpoints exactly (head-only resolution, rest of the chain discarded), just
  reached via the resolver's *other* existing path (exact-qname match against a real synthesized
  instance) instead of a `features:` declaration SysMLv2 content never has reason to carry.
  Confirmed empirically — fixture + both `n2` **and** `connectivity --format json` — to produce
  real, visible wiring for the realistic, common case. `n2` turned out to have two of its own
  unrelated, pre-existing limitations, found while cross-checking rather than trusting one tool's
  output alone (both in `crates/syscribe/src/n2.rs`, neither touched by this requirement, neither
  this requirement's job to fix): its `collect_edges` reads only the first two `ends:` entries of
  any n-ary connection — native or SysMLv2-lifted alike — so a three-way `connect (a, b, c)` never
  shows the `a`↔`c` edge in `n2`, only `a`↔`b` (root-caused by reading; an earlier draft of this
  addendum mischaracterized this as a display-only "one edge per matrix cell" quirk before the
  actual `collect_edges` code was read closely enough to find the real cause); and its **scoped**
  `n2 <qname>` builds its axis exclusively from `features:` (`subpart_axis`), which a
  SysMLv2-synthesized part never populates, so `n2` scoped to any SysMLv2 subtree reported no
  parts at all regardless of this requirement as originally shipped — only unscoped `n2`
  (whole-model axis, built differently) and `connectivity` benefited from this lift at first.
  `connectivity` correctly builds a full star over every end and was the tool actually used to
  confirm the n-ary case end-to-end. (The scoped-`n2` gap was closed shortly after by
  `REQ-TRS-SYSMLV2-011`'s own addendum below, which widens `subpart_axis` itself; the n-ary
  `collect_edges` limitation remains open.)
- **Rejected: also synthesizing matching `features:` entries**, to route through the *same*
  resolution path a hand-authored model would use. Rejected because it would (a) duplicate data
  already present in a different, already-correct form (each subpart's own synthesized child
  element and its `typedBy:`), inviting the two representations to drift, and (b) only resolve at
  *type* granularity (collapsing every instance of the same `PartDef` onto one shared node,
  `resolve_endpoint`'s own behavior for the `features:` path) — strictly less precise than
  qualifying directly to the *instance* qname, which resolves distinct subpart usages to distinct
  nodes even when they share a type.
- **Consequence, disclosed rather than silently accepted:** port-level (or deeper)
  specificity is lost — two different ports on the same pair of subparts collapse onto the same
  instance-level edge. This is the identical granularity loss `resolve_endpoint`'s own
  `features:` path already has for a hand-authored model (deliberate MVP scope, sub-decision
  above, not a new gap this requirement introduces); reaching finer-than-instance precision would
  require this module to also resolve inheritance to know which ports a usage actually has, which
  `ADR-SYS-SYSMLV2-001` sub-decision 2 already, deliberately, doesn't attempt.
- **`variant part` coverage was silently missing from an earlier draft, caught by review.** The
  lift was first wired only into `convert_part_def`/`convert_part_usage`, not into
  `convert_variant_usage`'s `Part` branch — a genuine, undisclosed gap (unlike the deliberate
  `Package`/`Requirement` descope `REQ-TRS-SYSMLV2-009` states explicitly), since a `variant part`
  usage shares the identical `PartUsageBody` shape `REQ-TRS-SYSMLV2-008`/`-009` already extended
  their own lifts to. Fixed by wiring `part_usage_connection_entries` into that branch too, the
  same way `with_syscribe_meta`/`with_doc` already were.

## Addendum: `n2`'s scoped axis widened to include SysMLv2 children (`REQ-TRS-SYSMLV2-011`)

`REQ-TRS-SYSMLV2-010`'s addendum above already disclosed that `n2 <qname>`'s axis (`n2.rs`'s
`subpart_axis`) is `features:`-only, so scoped `n2` never sees a SysMLv2 subtree. This addendum
closes that gap, choosing the fix mechanism deliberately.

- **Widen `subpart_axis` to add qname-containment as a second, additive source — not a new
  `sysmlSubmodel:`-aware code path.** `subpart_axis` gains one more per-element check: is a
  candidate's qname a direct child (`<scope>::<name>`, no further `::`) of the current frontier
  element? This has nothing SysMLv2-specific in it — it's the same containment relationship
  `graph.rs`'s `Contains` edge already establishes for every element in the model, regardless of
  origin. **Rejected:** gating the new check behind `sysmlSubmodel: true`, which would have made
  the fix a special case rather than a general one, and would have missed the (admittedly rarer,
  but real) case of a hand-authored model that nests a `PartDef`/`Part` as a real child file
  instead of an inline `features:` entry — that shape gets the exact same, pre-existing "invisible
  to scoped `n2`" gap today, for the identical reason, and deserves the identical fix.
- **Rejected: synthesizing `features:` entries during ingestion instead of touching `n2.rs`
  directly**, mirroring `REQ-TRS-SYSMLV2-010`'s own earlier rejection of the same idea for
  `graph.rs`'s connection-edge resolver. Same two reasons apply again: duplicated data inviting
  drift, and `features:`-path resolution in `n2.rs` (like `graph.rs`) only resolves to the
  *type*, not the instance — `n2`'s axis would still be less precise (type-collapsed) than
  containment-based inclusion gives it directly.
- **`is_part`'s existing `PartDef`/`Part`-only filter is unchanged, deliberately.** A `Port`
  endpoint (e.g. this repository's own worked-example `powerLink connect powerPort to
  rotorConfig;`) still never appears on `n2`'s axis — widening `is_part` itself, or teaching `n2`
  to resolve a `Port` endpoint up to its owning `Part`, is a different, unscoped concern this
  requirement doesn't attempt.

## Addendum: local, lookahead-only resolution of a two-segment `connect` endpoint (`REQ-TRS-SYSMLV2-013`)

`REQ-TRS-SYSMLV2-010`'s head-only qualification is correct but lossy when a `.sysml` author
explicitly redeclares the referenced feature on the usage itself, rather than only inheriting it
from the type — `connect a.fooProvider to b.fooClient;` where `a`'s own body genuinely declares
`interface fooProvider : IFoo;` has a real, already-parsed answer sitting right there in the AST
that head-only qualification was discarding unconditionally.

- **Resolution stays purely local — no resolver, no global element list, no inheritance
  reasoning.** `find_sibling(head)` searches only the *same enclosing body* the `connection` usage
  itself lives in, for a `part` usage named by the head; if found, that usage's own already-parsed
  body (not a separately-synthesized `RawElement` — this all happens before any child conversion
  for that usage has occurred) is searched for a direct child named by the tail. This is
  deliberately narrower than "resolve like any other cross-reference" (the originating issue's own
  phrasing) — a real resolver-based approach would need the complete, cross-file element graph,
  which doesn't exist yet at the point `ingest_subtree` is converting one file's own AST. Rejected
  for the same reason a global lookup was rejected everywhere else in this module: this feature
  doesn't need it, and reaching for it would be a much larger, cross-cutting change (deferring
  connection-entry construction to a second pass after the whole model is known) for a case that's
  fully answerable from the AST already in hand.
- **Only a genuinely two-segment chain is eligible; three-plus segments always fall back.**
  Extending the lookahead to walk multiple levels deep (`a.b.c`, matching a nested `part` usage's
  own nested child) was considered and rejected as unnecessary complexity for a case the
  originating issue's own acceptance criteria didn't ask for — `REQ-TRS-SYSMLV2-013`'s own worked
  example is two segments (`a.fooProvider`), and every real motivating case found in practice was
  as well. A future requirement can widen the recursion depth if a concrete need for it surfaces;
  the one-level lookahead doesn't need restructuring to get there, just a loop instead of a single
  step.
- **The head must be a `part` usage specifically — not a `port`/`attribute` sibling, not a `part
  def`.** A connect endpoint's head is, definitionally, the thing that structurally *has* the
  nested feature the tail names; a `port`/`attribute` sibling has no body of its own to search
  (its shape doesn't carry nested named children the way a `part` usage's does), and a `part def`
  isn't the local usage instance a `connect` clause actually wires. Both fall back to head-only,
  same as any other non-match.
- **No `item` usage arm in the tail-matching search — confirmed, not assumed, to be correct.**
  `PartUsageBodyElement` (a `part` *usage*'s own body-element enum) carries no `ItemUsage` variant
  at all in this grammar version, unlike `PartDefBodyElement`'s — so a `part` usage genuinely
  cannot declare a nested `item` usage in the first place, verified against the parser's own enum
  definition rather than inferred from the absence of test coverage.

## Addendum: `W542` truncation warning for a genuinely two-segment, non-redeclared `connect` endpoint (`REQ-TRS-SYSMLV2-015`)

Issue #104: `REQ-TRS-SYSMLV2-013`'s local-redeclaration lookahead only reaches a feature explicitly
redeclared on the usage — the far more common case, a feature *inherited* from the head's type and
never redeclared, still silently truncates to the head-only edge, with nothing in `validate`
output distinguishing "resolved" from "silently dropped." Confirmed against a real, multi-file
CarOS submodel: every ordinary composed `part` reference hit this path, none of them redeclaring.

- **Full resolution through the inherited type was rejected as out of scope, for the same reason
  `REQ-TRS-SYSMLV2-013` itself stayed AST-local.** Resolving `a.fooProvider` when `fooProvider` is
  declared on `a`'s *type* (`A`), not on `a`'s own usage body, needs that type's full definition —
  which may live in a different file, processed before or after this one, and isn't available as a
  `RawElement` yet at the single-file, ingest-time point `qualify_connection_end` runs at. Deferring
  connection-entry construction to a second pass after the whole model is known (so a real resolver
  could run) was considered and rejected as a much larger, cross-cutting restructuring for a
  narrower problem than it would solve — the same reasoning `REQ-TRS-SYSMLV2-013`'s own addendum
  above already applied to rejecting a global resolver for this exact call site.
- **A warning instead: `W542` fires exactly when `qualify_connection_end` falls back to head-only
  for a genuinely two-segment chain** — the identical condition its own lookahead logic already
  isolates, so detecting "was this truncated" costs nothing beyond returning the fact alongside the
  qname it already computes. No new AST traversal, no new resolver, no new global state.
- **Attached to the owning part element via `RawElement.derive_findings`, computed *before* that
  element exists as a `RawElement`.** `part_def_connection_entries`/`part_usage_connection_entries`
  run inside `convert_part_def`/`convert_part_usage`/`convert_variant_usage`, before `push_synth`
  creates the owning element — so truncation messages are threaded back as plain `Vec<String>`
  alongside the `connections:` YAML value, and attached to `out.last_mut()` (the element `push_synth`
  just pushed) one statement later, via a small shared `push_connection_truncation_findings` helper
  used at all three call sites. This mirrors `W540`'s existing pattern of a post-hoc
  `derive_findings.push` onto an already-synthesized element, not a new plumbing mechanism.
- **Three-plus-segment chains stay silent, unchanged.** `REQ-TRS-SYSMLV2-013`'s addendum above
  already documents, as a deliberate decision, that a chain beyond two segments always falls back
  to head-only with no attempt at resolution — that decision isn't revisited here; `W542` fires
  only for the narrower two-segment case this issue actually reported.

## Addendum: doc-comment `@Syscribe*` directives for `interface def`/`port def`/`connection def` (`REQ-TRS-SYSMLV2-014`)

Issue #100 asked for `REQ-TRS-SYSMLV2-008`'s real `@Name { field = value; }` metadata annotations
to widen from `part def`/`part` to `interface def`/`port def`/`connection def`. Investigated
before implementing, per this module's own established discipline (the same two-round pattern
`REQ-TRS-SYSMLV2-013`'s addendum above used): confirmed by direct inspection of the vendored
`sysml-v2-parser` source, in both the pinned 0.53.0 and the latest 0.54.0, that
`InterfaceDefBodyElement`, `PortDefBodyElement`, and `ConnectionDefBodyElement` carry **no
`MetadataAnnotation` variant at all** — not a missing `ingest.rs` dispatch arm the way an unmapped
element kind is, but a genuine absence in the grammar production for these three body kinds.
`@SyscribeImplementedBy { path = '...'; }` inside an `interface def { }` is a hard parse error
(`W541`), confirmed empirically, exactly matching the issue's own reported evidence.

- **Real fix requires an upstream parser change, which this repository doesn't own.**
  `sysml-v2-parser` is a plain crates.io version dependency (`sub-decision 2` above), not a
  vendored/forked local copy. Widening these three enums to accept `@Name { ... }` is a grammar
  change in a crate this repository doesn't control the source of (`elan8/sysml-v2-parser`).
  Forking/vendoring the parser to make that change locally was considered and rejected — it would
  reverse sub-decision 2's deliberate architectural choice (a trusted, non-executing, compile-time
  dependency over owning a semantic engine) for the sake of one field-lift issue, a much larger and
  higher-risk change than the problem warrants.
- **Doc-comment-embedded directive lines as a deliberate, different, substitute syntax.**
  `REQ-TRS-SYSMLV2-014` recognizes `@SyscribeDomain: ...`/`@SyscribeIntegrity:
  ...`/`@SyscribeShortName: ...`/`@SyscribeImplementedBy: ...` lines inside the `doc /* ... */`
  comment these three element kinds already support (`REQ-TRS-SYSMLV2-009`), stripping a
  recognized line out of the lifted `doc:` text and writing the corresponding frontmatter field
  instead — landing on exactly the same fields `REQ-TRS-SYSMLV2-008` lifts, through a text-scan of
  already-lifted doc content rather than a second `MetadataAnnotation`-walking function. This is
  explicitly **not** presented as the same syntax as the real `@Name{...}` annotation form — a
  `.sysml` author writing `interface def`/`port def`/`connection def` metadata uses a visibly
  different spelling (a colon-suffixed line inside a comment, not a structural annotation before a
  member) specifically because the real form has nowhere to parse to for these three kinds. Should
  upstream ever add the missing `MetadataAnnotation` coverage (issue #100's suggested path 1), this
  directive mechanism is not retired — it becomes a second, always-available spelling, the same way
  a stable `id` and a qualified name are both valid cross-reference targets today.
- **Reuses the lifted doc string, not a second AST walk.** The directive scanner runs over the
  text `doc_lift` (`REQ-TRS-SYSMLV2-009`) already produced for that element, rather than
  re-inspecting `DocComment` AST nodes directly — one text-processing step, not a duplicate
  traversal of the body-element list already walked once for the doc lift itself.
- **Last directive wins per field**, matching `REQ-TRS-SYSMLV2-008`'s existing behavior for
  multiple real `@Syscribe*` annotations of the same name on one element — no new "which one
  applies" rule invented for the doc-comment form.

## Addendum: scoped `typedBy:` resolution for `W600` (`REQ-TRS-SYSMLV2-016`)

Issue #105 reported that `REQ-TRS-VAL-017`'s `W600` suppression (a `Part` usage whose `typedBy:`
target itself carries documentation) only fired for a same-package reference — a cross-package
`part x : Services::Documented;`, `Documented` declared in a *different* `package` than `x`, still
raised `W600` even though the reference resolves correctly everywhere a human reads it (`links`,
`show`) and the target genuinely has documentation.

- **Root cause confirmed by direct inspection, not assumed from the issue's own diagnosis.** The
  issue's own "Proposed approach" assumed a working, scope-aware resolver already exists elsewhere
  in the codebase (citing `contains`/`featureTyped`/`connection` edges and cross-file package
  merging as evidence) and asked for the `W600` check to reuse it. That resolver doesn't actually
  exist: `graph.rs`'s `TypedBy` edge does an exact-index lookup with no fallback at all, and
  `Resolver::resolve_ref` (what `REQ-TRS-VAL-017` actually used) does exact qname / stable-ID /
  display-name matching only — no scope-relative resolution. `links`' apparent success at
  resolving `Services::Documented` (the CLI's `(matched: ...)` line) turned out to be a **fuzzy
  string-similarity fallback** in `query.rs::resolve`, a display-only heuristic that happened to
  score the real target highest for this particular input, not a real namespace resolver.
  Confirmed by reproducing the exact issue scenario and testing `connectivity`/`check-ref`/the
  `TypedBy` graph edge directly: none of them resolve the cross-package reference either. This
  changed the fix from "route through an existing mechanism" to "build the missing mechanism."
- **`Resolver::resolve_scoped_ref` implements real, minimal scoped-namespace lookup**: given the
  referencing element's own qname, it tries the reference prefixed by each enclosing package in
  turn — innermost first, walking outward one `::`-segment at a time (the same prefix-walk
  `graph.rs`'s `Contains` edge already establishes as this codebase's convention for "enclosing
  scope") — down to the model root, then falls back to the existing `resolve_ref` unchanged. This
  mirrors real SysML v2 namespace-lookup semantics (search the local scope, then each enclosing
  scope outward) closely enough for `typedBy:`/`supertype:` purposes without building a full
  semantic-scoping engine.
- **Wired into `W600`'s suppression check only, not into `graph.rs`'s `TypedBy` edge, the
  dangling-`typedBy:` check, or `W007`'s "never used as a supertype or type" tracking** — all four
  share the identical root cause (a package-relative SysMLv2-authored reference not resolving via
  plain `resolve_ref`), confirmed empirically in the same repro this addendum used. Widening every
  one of them was considered and rejected for this issue specifically: `#105`'s filed defect and
  acceptance criteria are `W600`-scoped, each of the other three call sites has its own blast
  radius (a `connectivity`/`n2` edge silently appearing where none did before is a more
  consequential behavior change than a warning going quiet), and `resolve_scoped_ref` is written as
  a general, reusable `Resolver` method precisely so a future issue can widen any of those three
  without re-deriving the resolution logic. Scope creep beyond one filed, well-bounded defect was
  deliberately avoided, the same discipline `REQ-TRS-SYSMLV2-013`'s addendum above applied to its
  own local-lookahead widening.

## Addendum: widening scoped resolution to `W007` and `graph.rs`'s `TypedBy` edge (`REQ-TRS-SYSMLV2-017`)

Issue #107 followed directly on the previous addendum's own deferred scope: it confirmed, against
the same live CarOS (`sabaton-caros`) architecture submodel, that 35 of 36 `W007` ("defined but
never used as a supertype or type") warnings there were false positives, all sharing the identical
root cause `REQ-TRS-SYSMLV2-016` had already diagnosed and fixed for `W600` — a `.sysml`-authored
`typedBy:`/`supertype:` value is frequently package-relative text (e.g. `Services::Documented`
written from inside a different package), which the plain `Resolver::resolve_ref` only resolves
when it happens to already equal the target's full model-root qname. Only the top-of-hierarchy
`CarOS` element itself was a genuine unused type.

- **`W007` widened.** Both the top-level `supertype:`/`typedBy:` scan and the nested `typedBy:`
  scan (`collect_typed_by_refs`, walking `features:`/`connections:`/`flowConnections:`/
  `bindingConnections:`/`successionConnections:`/`performs:`/nested `ports:`) now resolve through
  `resolve_scoped_ref(elements, <referencing element's own qname>, r)` instead of the plain
  `resolve_ref`. `exhibitsStates:` is deliberately left alone — it is never synthesized by SysMLv2
  ingestion (no `.sysml` construct maps to it), so it is always already fully qualified from the
  model root by this format's own hand-authored convention, and widening it would be a no-op at
  best and untested surface at worst.
- **`graph.rs`'s `TypedBy` edge widened too**, judged safe to include in the same change unlike the
  previous addendum's "each has its own blast radius" caution: on inspection, the edge's *previous*
  behavior was not merely unscoped but strictly narrower than `resolve_ref` — a bare `idx.get(s)`
  exact-qname lookup, with no id/display-name fallback at all. So the previous addendum's worry
  ("a `connectivity`/`n2` edge silently appearing where none did before is a more consequential
  behavior change than a warning going quiet") was re-examined and found to cut the other way here:
  every edge this widening adds is one that was semantically real all along (SysML v2's own
  namespace-scoping rules already make the reference resolve) and simply never appeared due to the
  bug, confirmed directly — `connectivity` on the issue's own repro showed a bare, edgeless node
  before this fix and the correct `[typedBy]` edge after. No case was found, in the existing test
  suite or by construction, where this widening could turn an *incorrect* non-edge into an
  incorrect edge: `resolve_scoped_ref` only ever produces a match that real SysML v2 namespace
  lookup would also produce.
- **Left open, same posture as before:** the `Supertype` edge in `graph.rs` (only `TypedBy` was
  named in scope by both the issue and this requirement) and `mutate::guard`'s dangling-`typedBy:`
  check (`EREF`, gating MCP guarded-write commits) — a write-path guard rail widening deserves its
  own scrutiny (a previously-refused commit becoming silently accepted is a different risk profile
  than a validator warning going quiet or a read-only graph traversal gaining an edge), not folded
  into a read-path fix. Tracked as a future issue if a concrete need arises.
- Not independently re-run against the real, external CarOS/`sabaton-caros` submodel from inside
  this repo (it lives outside this tree) — the fix is instead verified against the issue's own
  minimal two-package repro, reproduced faithfully as `REQ-TRS-SYSMLV2-017`'s qual test case
  (`TC-TRS-SYSMLV2-017`) and as a `syscribe-model` integration test driving the real SysMLv2 ingest
  pipeline end-to-end (`sysmlv2_typed_by_scoped.rs`), both confirming the exact false-positive
  pattern the issue described is gone while a genuinely unused `*Def` still fires.

## Addendum: `state def`/`action def` mapping — partial reversal of sub-decision 3 (`REQ-TRS-SYSMLV2-018`/`-019`)

Sub-decision 3 above drew the mapped-element-kind boundary narrow and named "behavior bodies" as
its own canonical example of what stays outside it. This addendum moves `state`/`action`
specifically out of that deferred set — not a reversal of the parse-broad/map-narrow *principle*
(`REQ-TRS-SYSMLV2-007` still holds it, and still explicitly defers `calc`/`constraint`/`case`/
`analysis`/`verification def`), but a boundary move for two kinds only, made possible by two things
that weren't true when sub-decision 3 was written: `StateDef`/`ActionDef` now have real, tested
`satisfies:`/`verifies:` traceability participation for hand-authored elements (this session's
`satisfies:`-shape audit, itself mirroring `refines:`'s `E316`/`REQ-TRS-MG-010` precedent), and the
target schema already exists, exercised by real hand-authored elements in this repo's own
`model/Behavior/` — this addendum maps onto that existing schema, it does not invent one.

- **A real, non-negotiable ceiling, not a Syscribe scope choice.** `fork`/`join`/`decide`/`merge`
  block bodies are parsed by the pinned `sysml-v2-parser` (`= "0.54.0"`) and then discarded by the
  parser itself: `FirstMergeBody`, the AST type backing all four, is `Semicolon | Brace` where
  `Brace` carries **no data at all** — confirmed directly against the vendored crate's source, not
  inferred. No mapping design on Syscribe's side, at this pinned version, can recover what a
  `fork { ... }`/`join { ... }`/`decide { ... }`/`merge { ... }` block actually contains. These four
  become flat `controlNodes:` markers (`{name, kind}` only) — the same shape the hand-authored
  convention (`MissionExecution.md`'s `ForkNode`/`JoinNode`) already uses for exactly this reason:
  a control node with no recoverable internal structure. *Rejected:* waiting for or forking the
  parser to retain fork/join/decide/merge bodies — out of proportion for a capability this
  requirement doesn't need (the point is state-machine/activity traceability participation, not
  full activity-diagram fidelity), and upstream parser behavior is not this project's to fix.
- **`if`/`while`/`loop`/`for` recurse for real**, unlike the four above — `IfStmt.then_body`/
  `.else_body`, `WhileStmt.body`, `LoopStmt.body`, `ForLoop.body` are all typed `ActionDefBody`
  (confirmed against the AST directly) and genuinely retain their nested content, so
  `subActions:`'s `IfAction`/`LoopAction` entries carry a real, recursively-built `then:`/`else:`/
  `body:` — matching `TakeoffAction.md`'s `LoopAction`/`MissionExecution.md`'s `IfAction` worked
  examples exactly.
- **Guard/condition rendering (`render_expression`) is Syscribe-owned and revisitable, explicitly
  distinct from the ceiling above.** Transitions/conditions/assign operands are general
  `Expression`s (23 variants); the common shapes (literals, references, binary/unary operators via
  the parser's own `as_str()`) render exactly, but the long tail (`Classification`/`Select`/
  `Collect`/`Conditional`/`MetaCast`/`TypeCheck`/`CollectionOp`/`MetadataAccess`/`Extent`) falls back
  to a fixed, kind-naming placeholder rather than vanishing — a guard must never disappear, since
  `W072`'s non-determinism check depends only on the field being present. *Rejected:* span-slicing
  the original source text for a fully faithful rendering — would require threading file content
  through every one of the ~20 existing conversion functions across the whole dispatch chain (none
  of which carry it today, only the file *path*), for a benefit (verbatim guard text for
  uncommon expression shapes) that doesn't change what any existing validator check actually does
  with the field. Revisitable later without touching the ceiling above, since it's a Syscribe
  rendering choice, not a parser fact.
- **`entry`/`do`/`exit`'s own nested body content is not mapped**, only the referenced action's
  name. `EntryAction`/`DoAction`/`ExitAction.body` is typed `StateDefBody` — the *state*-body
  grammar, not an action-body grammar, confirmed a parser-leniency artifact rather than deliberate
  per-action-body semantics — and the native schema has no field to hold nested content there
  regardless (`entryAction:`/`doAction:`/`exitAction:` are `string | {name, typedBy}` only). A
  deliberate, bounded gap, not an oversight.
- **`isParallel:` is not representable in this parser version at all.** Neither `StateDef` nor
  `StateUsage` carries a parallel/orthogonal-region flag (confirmed against both struct
  definitions) — left unset, not defaulted to `false` (which would be a false claim, not an absence
  of information).
- **Naming synthesis for unnamed control-flow constructs** (`if_1`, `while_1`, `perform_1` for an
  anonymous `perform action { ... }`, …) is a Syscribe-owned convention, not a parser fact — the
  grammar itself gives `IfStmt`/`WhileStmt`/`LoopStmt`/`ForLoop` no name field at all, yet
  `successionConnections:` needs a stable identifier to reference. Deterministic and stable across
  re-ingestion of unchanged source (a per-enclosing-body, ordered counter), but not guaranteed
  stable across an *edit* that reorders sibling constructs of the same kind — acceptable for a
  read-only ingestion feature with no round-trip authoring, tracked here rather than silently
  assumed.

## Addendum: `view def`/`viewpoint def`/`rendering def` mapping — further reversal of sub-decision 3 (`REQ-TRS-SYSMLV2-020`/`-021`/`-022`)

Continuing the boundary-move pattern the previous addendum established for `state`/`action`, this
addendum moves the six view-family kinds (`ViewDef`, `ViewUsage`, `ViewpointDef`, `ViewpointUsage`,
`RenderingDef`, `RenderingUsage`) out of sub-decision 3's deferred set. Same posture: the
parse-broad/map-narrow *principle* is untouched, only the mapped-set membership grows, and the
target schema already exists — exercised by real hand-authored elements
(`model/Viewpoints/SystemsEngineerViewpoint.md`, `model/Views/SystemArchitectureView.md`) and two
existing validator checks (`W500`, `W502`), both scoped to `ElementType::View` only.

- **`ViewDef` cannot syntactically carry `satisfies`/`expose` in this grammar, and that's not a
  gap.** `ViewDefBodyElement` (confirmed against the vendored crate's own `src/ast/view.rs`) carries
  `Doc`/`MetadataAnnotation`/`Filter`/`ViewRendering` only — no `Expose`/`Satisfy` variant at all.
  Those two only exist on `ViewBodyElement`, a `view` *usage*'s own body. This lines up exactly with
  `W500`/`W502` already being `View`-only, never `ViewDef`-only, so there is no tension to paper
  over: the native schema's own validated shape already anticipated this asymmetry.
- **`ExposeMember`/`SatisfyViewMember` body content is parsed and then discarded by the vendored
  parser itself — a real, non-negotiable ceiling, the same class of fact as the previous addendum's
  `FirstMergeBody` ceiling.** `ExposeMember.body`/`SatisfyViewMember.body` are both typed
  `ConnectBody`, a bodyless `Semicolon | Brace` enum with no payload at all (confirmed directly
  against the source). The BNF's optional `expose <target> [ <expr> ]` filter suffix is likewise
  parsed and its span thrown away (`src/parser/view.rs::expose_member`'s own comment: "skip content
  to reach body") — `ExposeMember` carries no `filter` field to receive it. Neither can be recovered
  by any mapping design on Syscribe's side at this pinned parser version.
- **`expose:` is always emitted as a flat plain string, never the richer `{ref, isRecursive,
  filter}` map form — a deliberate choice, not a missed opportunity, and one that sidesteps a
  pre-existing, unrelated bug rather than replicating it.** `ExposeMember.target` already includes
  any `::*`/`::**` suffix textually (confirmed against the parser's own diagnostic tests — `vehicle`,
  `vehicle::*`, `vehicle::**`, `vehicle::*::**`, dotted feature-chains all show up verbatim in
  `target`), so a flat string loses nothing `is_import_all`/`is_recursive` would otherwise add. This
  also happens to matches both real hand-authored `expose:` lists in `model/` (always flat qname
  strings) and sidesteps a real, pre-existing inconsistency worth naming explicitly: `validator.rs`'s
  `W502` map-form branch reads a `ref` key, while `spec/markdown-sysml-format.md` §8.14.3 documents
  `target` as the schema key. Fixing that mismatch is out of scope for this requirement — it predates
  this feature and affects hand-authored map-form `expose:` entries too, not just SysMLv2-sourced
  ones — but emitting flat strings here means SysMLv2-synthesized `expose:` entries are never
  affected by it either way.
- **No dedicated `Viewpoint` usage `ElementType` exists, so `ViewpointUsage` maps onto `View`.** The
  native schema's own documentation already frames `View` as "usage of a ViewDef or ViewpointDef" —
  this requirement takes that framing literally rather than inventing a new element kind for a
  usage-level distinction the schema itself doesn't draw.
- **`ViewpointDef`/`ViewpointUsage` reuse `RequirementDefBody` verbatim — confirmed structural
  identity, not a coincidental resemblance.** Both `ViewpointDef.body` and `ViewpointUsage.body` are
  literally typed `RequirementDefBody` in the AST, and the parser's own `viewpoint_def`/
  `viewpoint_usage` functions call straight into `requirement_def_body(...)`. `stakeholders:`/
  `concerns:` come from the same `Stakeholder`/`Purpose` variants a plain `requirement def` already
  exposes.
- **`methods:`/`satisfiedBy:` on `ViewpointDef` are deliberately never computed — not an oversight,
  and not merely "no AST source."** Even if a whole-model inversion pass were built (scanning every
  `view`'s own `satisfy <viewpoint>;` clause and writing the result back onto the `ViewpointDef` it
  names), doing so would point the link the wrong way per §12.1's OSLC upstream-link-direction rule:
  the `View` should hold the reference to the `ViewpointDef` it satisfies, not the reverse. Leaving
  these two fields unset is the traceability-correct choice, not just the cheaper one.
- **`PartUsageBodyElement` has zero coverage for the whole family — and unlike the analogous
  `ActionDef` gap in the previous addendum, this one is a genuine parser-level rejection, not a
  silent per-kind skip.** A `view`/`viewpoint`/`rendering` declared directly inside a `part` usage
  body fails to parse outright (confirmed empirically: the enclosing `.sysml` file's parse fails with
  a real diagnostic, gracefully degrading to a `W541` finding per `REQ-TRS-SYSMLV2-006`, not a crash
  and not a synthesized element) — stronger than "this dispatch site doesn't have an arm for it,"
  because there is no arm *to* have; the grammar itself doesn't accept the construct in that
  position.
- **The narrow nested-`view` shape inside a `rendering`/`render` usage body is deliberately not
  recursed into.** `RenderingUsageBodyElement::ViewUsage` exists specifically for the
  `view :>> columnView[N] { render ...; }` redefinition pattern (confirmed against real SysML v2
  standard-library fixtures — `Views Example.sysml`, `11a-View-Viewpoint.sysml`) — narrow, not
  representative of ordinary modeling, and there is no native "nested view" field on `RenderingDef`/
  `Rendering` to hold it regardless. *Rejected:* modeling it as a special-cased inline field —
  disproportionate for a single, standard-library-specific idiom.

## Addendum: `concern def`/`concern` mapping — further reversal of sub-decision 3 (`REQ-TRS-SYSMLV2-023`)

Direct follow-on to the previous addendum, moving `concern def`/`concern` out of sub-decision 3's
deferred set. Native `ElementType::ConcernDef`/`ElementType::Concern` already existed
(`element.rs:110,133`) but were reachable from neither hand-authored content (no `type: ConcernDef`
file exists anywhere in `model/`) nor SysMLv2 ingestion before this addendum — this closes the gap
`REQ-TRS-SYSMLV2-021`'s Viewpoint work opened but didn't need to close itself.

- **No separate `ConcernDef` struct exists in the vendored parser at all — a real, structural
  difference from View/Viewpoint/Rendering, not a smaller version of the same pattern.** A single
  `ConcernUsage` AST node (confirmed directly against `sysml-v2-parser-0.54.0/src/ast/requirement.rs:305-320`)
  parses both `concern def X` and `concern x` textual forms; `is_definition: bool` is the sole
  discriminator, and the struct's own doc comment states outright that the BNF's `ConcernDefinition`
  production "is not modeled as a distinct struct." Unlike the Viewpoint precedent (where Syscribe's
  native schema was the *narrower* side — no dedicated `Viewpoint` usage `ElementType` existed, so
  `ViewpointUsage` had to fold onto `View`), here Syscribe's native schema is the *richer* side: both
  `ConcernDef` and `Concern` already existed, so one conversion function branching on `is_definition`
  is the whole mapping — no folding, no invented element kind.
- **`ConcernUsage.type_name` carries a double meaning the AST itself doesn't disambiguate — confirmed
  by reading the parser function itself, not inferred from the struct shape.** `concern_usage`
  (`.../src/parser/requirement.rs:901-919`) calls the exact same `feature_usage_header` regardless of
  `is_definition`, populating one shared `type_name: Option<String>` field from whatever follows the
  `:`. For `concern def X : Y` this is semantically a supertype; for a bare `concern x : Y` usage
  it's semantically a typedBy — the same textual `:` syntax means two different relationships
  depending on `is_definition`, and the AST gives the mapping code no help telling them apart beyond
  that one boolean. `docs/PARSER_TECHNICAL_DEBT.md:64` (in the vendored crate) corroborates
  independently: concern usage "routes through the shared `usage.rs` header-parsing... alongside
  part/port/attribute/... usages" — i.e. `concern def` is parsed with the *usage* grammar, not a
  dedicated definition grammar, which is *why* the field is shared in the first place.
- **`ConcernUsage` is reachable only from `PackageBodyElement` — a strictly narrower surface than
  View/Viewpoint/Rendering, not merely "also missing from PartUsageBodyElement."** Confirmed absent
  from *both* `PartDefBodyElement` and `PartUsageBodyElement` (`grep -n "Concern"
  src/ast/structure.rs` → zero hits, in both directions) — the View/Viewpoint/Rendering family, by
  contrast, at least reached `PartDefBodyElement`. A `concern`/`concern def` nested inside *any*
  `part`/`part def` body fails to parse outright at this pinned parser version, degrading via the
  existing `W541` path, same posture as the narrower part-usage-only gap from the previous addendum
  — just one enum broader here.
- **`requires:`/`assume:`/`parameters:` are deliberately out of scope, not an oversight born of
  running out of time.** A `RequireConstraint`'s actual constraint content
  (`require`/`assume constraint <name> { ... }`) lives nested inside its own body's
  `ConstraintDefBodyElement::Expression` — real, buildable, but requiring the same class of
  expression-rendering work `render_expression` does for State/Action guards, and genuinely
  unattempted anywhere in `ingest.rs` today, including for native `Requirement`/`RequirementDef`
  (which share this exact same gap — `convert_requirement_def`/`convert_requirement_usage` don't
  lift `subject:`/`requires:`/`assume:` either, confirmed by reading them directly). `parameters:` is
  spec-documented (§8.11.5) but has no matching `RawFrontmatter` field at all today, for any element
  kind — inventing one for this increment alone would be scope creep unconnected to what a
  `concern`'s own AST can actually supply right now.
- **No new validator check ties `ViewpointDef.concerns:`/`RequirementDef.concerns:` to real
  `ConcernDef` elements — a deliberate deferral, not a missed opportunity.** The obvious next
  question after making `ConcernDef` real is whether a `W500`-style resolution check should follow.
  It doesn't, in this addendum, because both existing hand-authored Viewpoint files
  (`model/Viewpoints/{SystemsEngineerViewpoint,SafetyEngineerViewpoint}.md`) write `concerns:` as
  free descriptive prose today ("System-level architecture and decomposition", "Failure modes and
  effects", ...), not qnames — a resolution check would immediately fire on real, correct,
  already-committed content with no migration path offered in the same breath. Whether `concerns:`
  *should* move to qname references at all is a separate, real design question this addendum
  deliberately leaves open rather than forcing a hasty answer as a side effect of an unrelated
  mapping feature.

## Addendum: `flow def`/`flow` mapping and the `flowConnections:` lift (`REQ-TRS-SYSMLV2-024`)

Moves `flow def`/`flow` out of sub-decision 3's deferred set. Unlike Concern, `FlowDef`/`FlowUsage`
were already reachable from all three dispatch enums this module cares about — no parser-level
ceiling blocked the base mapping. The interesting content of this addendum is the
`flowConnections:` lift, and one real, empirically-discovered AST fact this session's "verify
against source, never assume" discipline caught mid-implementation.

- **`FlowDef`/`FlowUsage` are two distinct AST structs, closer in shape to the View/Viewpoint/
  Rendering precedent than to Concern's single-struct design.** `FlowDef { identification,
  specializes, body: DefinitionBody, membership }` and `FlowUsage { kind: FlowUsageKind, name:
  Option<String>, type_name: Option<String>, payload: Option<Node<PayloadFeature>>, from:
  Option<Node<Expression>>, to: Option<Node<Expression>>, body: DefinitionBody, membership }`
  (`sysml-v2-parser-0.54.0/src/ast/behavior.rs:349-389`) — two conversion functions,
  `convert_flow_def`/`convert_flow_usage`.
- **`ends:`/`itemType:` (§8.6.1, the shape `model/Flows/PowerFlowDef.md` uses) are not derivable
  from a `flow def`'s body — a real ceiling, not an oversight.** `FlowDef.body`/`FlowUsage.body`
  share a deliberately thin `DefinitionBody` (`DefinitionBodyElement`: `Error`/`Doc`/
  `OccurrenceMember`/`Other` only). Real fixtures show a `flow def` body *can* nest `attribute`/
  `part`/`flow` members (via the generic `OccurrenceMember(OccurrenceBodyElement)` variant), but
  nothing marks any of them as "this is an end port" the way a nested `StateUsage` was unambiguous
  for State. *Rejected:* guessing that the first nested `part`/`port` member is an end — no
  spec-grounded basis for that guess, and wrong more often than right for a body that can equally
  hold ordinary structural content.
- **A doc comment inside a `flow def`/`flow` usage body is not a direct `DefinitionBodyElement::Doc`
  — confirmed by parsing real source and inspecting the AST directly, not assumed from the enum
  shape (the implementation's first attempt got this wrong and a test caught it immediately).** It
  lands wrapped as `OccurrenceMember(OccurrenceBodyElement::Doc)` instead — `flow_body_doc` checks
  both shapes; every other `OccurrenceBodyElement` variant stays unwalked per the point above.
- **The `flowConnections:` lift mirrors `REQ-TRS-SYSMLV2-010`'s `connections:` lift almost exactly
  — the same dual pattern, verified against the live `connection_usage_entry`/
  `part_def_connection_entries`/`convert_connection_usage` code before writing a line of the flow
  equivalent.** Every `FlowUsage` found directly in a `part def`/`part` usage body — named or
  anonymous — is scanned into the owning part's `flowConnections:`; a *named* one additionally
  becomes its own standalone `Flow` element. `item_type:` (never `typedBy:`) is populated from
  `payload.type_name` (the `of` clause) or `type_name` (the bare `:` shorthand) — both item-shaped
  per real parser fixtures showing the two forms as parallel, interchangeable ways to say *what
  flows*, matching Syscribe's own spec framing of `itemType` as "shorthand: qualified name of the
  ItemDef carried by this flow." There is no AST field distinct from that item-type source that
  would represent "typed by an actual FlowDef", so `typedBy:` is never populated on a flow's own
  element or its `flowConnections:` entry.
- **A real, empirically-discovered AST fact that changed a shared helper, found only by testing
  against real parsed output rather than trusting the plan's assumption.** The plan assumed
  `connection_end_display` (the endpoint-to-string helper `REQ-TRS-SYSMLV2-010` already built) could
  be reused unchanged for flow endpoints. The first test run proved otherwise: `FlowUsage.from`/`.to`
  are typed as a general `Expression` (the value-expression grammar's postfix `.` chaining), *not*
  the dedicated `path_expression` production `connect` endpoints use — so `a.x` parses as nested
  `Expression::MemberAccess(FeatureRef("a"), "x")`, never `Expression::FeatureChainRef`.
  `connection_end_display` gained a new, recursive `MemberAccess` arm to handle this. Confirmed, by
  running the full existing connection-lift test suite afterward, not to change `connect` endpoint
  behavior at all — real `connect` endpoints never produce `MemberAccess` in the first place, so the
  new arm is purely additive for this module's existing callers.
- **`payload.multiplicity` (the `of name : Type[mult]` cardinality) is out of scope** — no
  multiplicity-to-string renderer exists anywhere in this module yet, the same class of descope as
  Concern's `requires:`/`assume:`.
- A `FlowUsage` nested inside an `ActionDef`/`ActionUsage` body stays excluded by
  `REQ-TRS-SYSMLV2-019`'s own, separate, pre-existing action-body walker — this addendum doesn't
  touch it. `InterfaceDefBodyElement`/`OccurrenceBodyElement`/`RequirementDefBodyElement` also carry
  a `FlowUsage` variant per the AST, but none of those bodies are recursively walked for nested
  elements anywhere in this module — unaffected, matching every other mapped kind's identical scope.

## Addendum: `enum def`/`enum` mapping — the simplest increment in this series (`REQ-TRS-SYSMLV2-025`)

Moves `enum def`/`enum` out of sub-decision 3's deferred set — though it was never *named* there in
the first place, unlike `analysis`/`case`/`calc`, which is itself worth noting: `EnumerationDef`/
`Enumeration` were simply overlooked when the original deferred-set list was written, not
deliberately excluded. `EnumDef`/`EnumerationUsage` are already reachable from all three dispatch
enums this module cares about — no parser-level ceiling blocked the base mapping, the same posture
as the Flow addendum above.

- **`EnumDef` has a dedicated, non-shared body type — and, uniquely among every mapped kind so far,
  that body type carries no `Doc` variant at all.** `EnumerationBody::{Semicolon, Brace { values:
  Vec<EnumeratedValue> }}` (confirmed directly against `sysml-v2-parser-0.54.0/src/ast/structure.rs`)
  is a flat list of literals with no room for an interspersed doc comment node — not even indirectly,
  the way Flow's `DefinitionBody` required an extra `OccurrenceMember` unwrap to reach `Doc`. A `doc
  /* ... */` written inside an `enum def` genuinely has nowhere to land in this parser version;
  `convert_enum_def` makes no `.with_doc(...)` call at all, confirmed by test (writing a real `doc`
  member into a fixture and asserting the synthesized element's `doc` stays `""`), not merely
  asserted from the struct shape.
- **`EnumeratedValue` carries only a `name` — a real, upstream parser ceiling against the spec's
  richer §8.5.2 sub-schema.** Any inline body or `= expr` initializer on a literal
  (`low = 0.25;`/`degraded { }`) is parsed and then discarded by the vendored crate itself before
  this crate ever sees it. `values:` entries can therefore only ever be `{name: ...}` — never the
  spec's optional `value:`/`valueKind:`/`unit:`/`metadata:` — confirmed by test against a fixture
  whose literals *do* carry initializers, showing only `name:` survives.
- **`EnumerationUsage.body` is exactly `AttributeBody`, the same shared type `AttributeDef`/
  `AttributeUsage`/`ItemDef` already use** — the existing `attribute_body_doc` helper is reused
  completely unchanged for `Enumeration`'s doc lift, the cleanest reuse win of this whole series (no
  new doc-collector function needed at all, unlike every prior increment).
- **`Enumeration` (the usage kind) has no documented frontmatter schema of its own anywhere in the
  spec** — only listed in the usage-type summary table as "usage of an EnumerationDef", with no
  dedicated subsection the way `Attribute` usage (§8.5.3) gets one. `EnumerationUsage.multiplicity`/
  `.is_end` have no obvious native field to receive them and stay unmapped — the same class of
  descope as Flow's `payload.multiplicity`.
- **A real, pre-existing, unrelated validator gap, named here but deliberately not fixed.** Neither
  of spec §11.7's two `EnumerationDef` MUST-report rules ("`supertype:` resolves to another
  `EnumerationDef`", "`values:` absent") exist in `validator.rs` today, for any origin — confirmed by
  `grep -n "EnumerationDef\|Enumeration\b" validator.rs` returning zero hits. Both existing
  hand-authored files (`model/Enumerations/{ArmStatus,FlightMode}.md`) already happen to satisfy
  both rules, so implementing them wouldn't break real content the way a new Concern-style check
  would have — but it's general validator-compliance work unconnected to SysMLv2 mapping
  specifically, and out of scope for this addendum. *Rejected:* picking it up anyway "since it's
  free" — conflating two independent pieces of work just because neither happens to be risky isn't a
  good reason to conflate them; a future increment can add these rules on their own merits, with
  their own test coverage, if and when someone actually wants them enforced.

## Addendum: `case def`/`analysis def`/`verification def` mapping — the case family (`REQ-TRS-SYSMLV2-026`/`-027`/`-028`)

Moves `case`/`analysis`/`verification` (the "case family") out of sub-decision 3's deferred set —
`use case def`/`use case` deliberately stays deferred, per the user's own explicit scoping choice.
Three requirements, one commit, one shared mechanism — mirroring the View/Viewpoint/Rendering split's
precedent of one requirement per distinct `ElementType` pair even when the underlying code is shared.

- **All six constructs share exactly one AST body type, `UseCaseDefBody` — not `RequirementDefBody`
  like Concern/Viewpoint.** Confirmed directly against `sysml-v2-parser-0.54.0/src/ast/requirement.rs`:
  `CaseDef`/`CaseUsage`/`AnalysisCaseDef`/`AnalysisCaseUsage`/`VerificationCaseDef`/
  `VerificationCaseUsage` (and, out of this scope, `UseCaseDef`/`UseCaseUsage`) all declare
  `body: UseCaseDefBody`. This is a genuine, structural confirmation of SysMLv2's own specialization
  hierarchy (`AnalysisCase`/`VerificationCase` specialize `Case`), not a coincidental resemblance —
  and it made a single shared `case_body_fields` extraction helper the obviously correct design,
  called by all six thin `convert_*` functions rather than duplicating the body walk six times.
- **`UseCaseDefBody` does carry a direct `Doc` variant — confirmed by reading the full
  `UseCaseDefBodyElement` variant list before writing any doc-lifting code, not assumed.** The Enum
  addendum's lesson (`EnumerationBody` has no `Doc` variant at all) made this an explicit
  verification step rather than a default assumption for this increment; the case family's body type
  turned out to behave like every increment before Enum, not like Enum itself.
- **`verifies:`/`verdictExpression:`/`verdictType:` (§8.12.3's `VerificationCaseDef`-specific fields)
  have no AST source at all — a real upstream ceiling, not a Syscribe choice.**
  `UseCaseDefBodyElement` carries no verify-statement or verdict-semantics variant; the closest thing,
  `RequirementUsage`, is documented in the parser's own source comment as a "directed `in requirement
  …` parameter," structurally unrelated to a `verify <target>;` statement. This lines up exactly with
  the vendored crate's own `docs/BNF_COMPLIANCE_MATRIX.md` caveat marking `case`/`analysis`/
  `verification` (the body-depth productions, as opposed to the header-level `case usage` etc.,
  separately marked `implemented`) as `partial`, "due to remaining body/member-depth gaps outside the
  promoted productions" — this addendum's descope is exactly that gap, not a design choice made to
  save effort.
- **Dispatch reachability is the most asymmetric of any increment in this series: only two of six
  kinds reach `PartUsageBodyElement`.** `PackageBodyElement` and `PartDefBodyElement` carry all six
  variants unboxed. `PartUsageBodyElement` carries *only* `AnalysisCaseDef`/`AnalysisCaseUsage` —
  `CaseDef`/`CaseUsage`/`VerificationCaseDef`/`VerificationCaseUsage` are confirmed absent from that
  enum entirely. A `case`/`verification` declared directly inside a `part` usage body fails to parse
  outright, degrading to `W541` — the same posture Concern's single-enum gap established, but here
  two of the six kinds are spared rather than none.
- **`use case def`/`use case` is deliberately out of scope — and a real correction to this session's
  own earlier assumption is worth recording.** Prior, pre-series notes had assumed `UseCaseDef`/
  `UseCase` was "already solved" because it has real, shipped validator coverage (`E316`, `W307`,
  several MagicGrid rules — `validator.rs:6337-6501,6526-6555,6576-6589,6691-6703`). That coverage is
  real, but it's entirely on the *native-model validation* side; at the *SysMLv2-ingestion* layer,
  `UseCaseDef`/`UseCaseUsage` were exactly as unmapped as everything else in this series before this
  addendum, and remain so after it — a clean, well-scoped follow-on candidate for a future increment,
  not something this addendum silently picks up.
- **`model/UseCases/*.md`'s three existing files are not schema-authoritative for this mapping** —
  worth recording since they were the only case-family-adjacent ground truth available. They diverge
  from §8.12's documented schema (`subject` expressed via a `features:` entry rather than a top-level
  `subject:` string; `extensionPoints:` as `{name, description}` maps rather than the documented list
  of strings; an undocumented `steps:` field used instead of `objectives:`). This mapping follows the
  spec text and the AST directly rather than these three files' own conventions, since `CaseDef`/
  `AnalysisCaseDef`/`VerificationCaseDef` themselves have no `model/` examples at all to check against.
- **No new validator check** — `CaseDef`/`AnalysisCaseDef`/`VerificationCaseDef`/`VerificationCase`
  have zero validation rules today, for any origin (confirmed: `grep -n "CaseDef\|AnalysisCase\|
  VerificationCase" validator.rs` returns zero hits) — the same class of pre-existing, unrelated,
  noted-but-not-fixed gap as Enumeration's missing §11.7 rules.

## Addendum: `allocate` clause lifting with post-merge endpoint resolution (`REQ-TRS-SYSMLV2-029`, GH #144)

A named `allocation` usage's `allocate <source> to <target>` clause is lifted onto the synthesized
`Allocation` as `allocatedFrom:`/`allocatedTo:` (§12.9 form 2), so ingested allocations feed the
unified allocation-edge set (`E314`, `W034`, `W503`, `matrix --allocations`) with no validator
change.

- **Resolution runs after the merge, not inside `ingest`.** `connect` lifting (`REQ-TRS-SYSMLV2-010`/
  `-013`) qualifies endpoints against the owning part with a purely local AST lookahead, because a
  connect endpoint is always a feature of the enclosing body. Allocation endpoints are the opposite
  case: they routinely cross packages (`allocate Logical::ctrl to Physical::ecu`) and name features
  a usage inherits from its type (`allocate sys.ctl to board.mcu`). `ingest` therefore carries the
  raw endpoint text, and `sysmlv2::resolve_allocation_endpoints` rewrites it once
  `ingest_sysml_submodels` has merged every synthesized element into the full element list
  (native Markdown elements included).
- **Head: innermost scope outward** — the same lookup order `Resolver::resolve_scoped_ref` already
  applies to ingested `typedBy:`/`supertype:` (`REQ-TRS-SYSMLV2-016`).
- **Chain tail: declared or inherited.** Each `.` segment resolves as `<cur>::<seg>`, or through
  `<cur>`'s `typedBy:`/`supertype:` chain (cycle-safe). This is the full-model resolver the
  `REQ-TRS-SYSMLV2-013` addendum noted `connect` lifting lacks; `connect` lifting is left unchanged
  here (out of scope for GH #144).
- **Failure modes reuse existing codes.** A truncated tail raises `W542` (widened from connect-only)
  and keeps the deepest resolved prefix as the edge endpoint; an unresolvable head is left as written
  for `E502`/`E503`. No new code.
- **Anonymous `allocate a to b;` stays unmapped** — no identity to synthesize an element against.

## Addendum: `constraint`, `calc`, `use case` and package `doc` mapping (`REQ-TRS-SYSMLV2-033`..`-036`)

Four of the kinds `W543` (`REQ-TRS-SYSMLV2-030`) reported as dropped now map onto native types
that already existed in the schema, so no new `ElementType` was needed.

- **Targets.** `constraint def`/`constraint` -> `ConstraintDef`/`Constraint` (§8.10);
  `calc def`/`calc` -> `CalculationDef`/`Calculation` (§8.9; the native name is `Calculation`, not
  `Calc`); `use case def`/`use case` -> `UseCaseDef`/`UseCase` (§8.12.4); package-level `doc` -> the
  `Package` element's doc body.
- **Expression text is preserved as an opaque string**, never interpreted: `expression:` on a
  constraint, `body:` (+ `bodyLanguage: kerml`) on a calc, produced by the existing
  `render_expression` used for transition guards. Constructs that renderer cannot print
  (conditional, select, collect, ...) appear as its fixed placeholder text — the same documented
  limitation as elsewhere. `bodyLanguage: budget` and `evaluate:` stay hand-authored.
- **`parameters:`** from `in`/`out`/`inout` declarations as `{name, typedBy, direction}`; a calc's
  `return` declarations are added with `direction: return` and the first also sets `returnType:`.
- **Use cases reuse the case-family lift** (`case_body_fields`) because the parser gives use cases
  the same body type as `case def`: `subject`, `actors`, `objectives`, `result`, `isAbstract`, doc.
  `include`/`extend` are not lifted: the AST carries a usage name, not the qualified target of the
  native `includes:`/`extends:`. A non-draft ingested `UseCaseDef` raises the existing advisory
  `W307`; no code is added or changed.
- **Reachability follows the parser.** Package level: constraint def/usage, calc def, use case
  def/usage. A `calc` *usage* and `use case` usage are also reachable in a `part def` body,
  `constraint` usage also in a `part` usage body; a package-level `calc` usage or a nested
  constraint *def* does not parse, so there is nothing to map (graceful `W541` as before).
- **`typedBy:` scoping is unchanged**: the new usages' `typedBy:` and defs' `supertype:` go through
  the same scoped resolver (`REQ-TRS-SYSMLV2-016`), so an unresolved target is `E111`/`W600` as for
  any other ingested element.
- **`W543` accounting.** The mapped kinds were removed from `unmapped_kind`; the advisory,
  `syscribe sysml` and MCP `sysml_submodels` therefore stop listing them. Remaining unmapped kinds:
  `metadata def`/`metadata`, `occurrence def`/`occurrence`, `individual def`, `actor`, `alias`,
  `satisfy` (package level), `dependency`, `filter`, `textual representation`, `library package`,
  `namespace` and the KerML declaration forms. No code is added or changed.
- **Not done.** Nested constraint members of a constraint body, `assert`/negation flags (not
  surfaced by the parser), `doc` on `requirement def`/`requirement`.

## Addendum: ingestion gap closure (REQ-TRS-SYSMLV2-043..048)

- **Mapped where a sound native target exists.** `alias` inside a named package -> the Package's
  existing `aliases:` field (the scoped resolver already honours it, so no new resolver);
  `library package`/`namespace` -> `Package` (the `standard` flag is dropped); package-level
  `metadata def` -> `MetadataDef`; package-level `satisfy R by X` -> `X`'s `satisfies:` when `X`
  resolves after the whole subtree is merged; `doc` on `requirement def`/`requirement`; and usage
  `multiplicity`/`subsets`/`redefines` into the same native fields a hand-authored usage uses.
- **Deliberately still unmapped.** `include`/`extend` of use cases: the pinned parser's
  `IncludeUseCase` carries only a name and a body, with no resolvable target, and SysML v2 has no
  `extend` construct; `metadata` usages, `occurrence`, `individual def`, `actor` (package level),
  `dependency`, `filter`, textual representation and the KerML declaration forms have no native
  target. They stay counted by `W543`.
- **No new validation code for typed-by kind.** An advisory when an ingested usage's `typedBy`
  resolves to a non-definition kind was evaluated and not added: the native model already reports
  unresolved targets (`E111`) and the strict part-vs-item typing rule is not one the native format
  enforces for hand-authored elements, so an ingestion-only check would be inconsistent and noisy.

## Addendum: parser upgrade evaluation, include/attribute-value ingestion, report accuracy (REQ-TRS-SYSMLV2-053..055, -059)

- **Parser upgrade evaluated and deferred.** `sysml-v2-parser` 0.57.0 (current; 0.56.0 also in the
  local cache) was tried against the whole workspace. The break is introduced by 0.55.0, not 0.56/0.57:
  every declaration name, short name and qualified reference became a source-span handle
  (`DeclarationName`, `QualifiedReferenceId`) that can only be read through the owning
  `ParsedDocument`, literal and comment text became spans likewise, the `Doc` variants were removed
  from the body-element enums, `Expression` was restructured (`MemberAccess`, `Index`, `Bracket`,
  `LiteralWithUnit`, `Tuple` and `Parenthesized` changed shape or were removed), `StateDefBody` and
  `PackageBody` gained span fields, and `Satisfy`, `TextualRep`, `FlowUsage`/`ConnectionUsageMember`
  and the use-case/metadata nodes changed fields. Compiling `syscribe-model` against 0.57 produced 363
  errors, all inside the 4,265-line `ingest.rs`, and fixing them is a re-derivation of every
  construct reader (names threaded through a document handle, a new expression renderer, new
  doc/metadata extraction), not an adaptation. A change of that size to the layer that every
  submodel test and every ingested model depends on cannot be validated in one change without
  risking silent mapping regressions, so the pin stays at `0.54.0` (reverted, tree clean).
  The upgrade is now a scoped follow-up: it must (1) thread a `&ParsedDocument` through every
  `convert_*` function, (2) rewrite `render_expression`/`connection_end_display`, (3) re-home
  `Doc`/`MetadataAnnotation` extraction, and (4) re-establish the full `sysmlv2_*` suite as the
  regression gate. What 0.57 would add that 0.54 cannot expose: a resolvable `include` target
  (`IncludeUseCase::target`) including the qualified and declaring forms, and richer
  connection/view usage declarations.
- **A drift guard replaces silent staleness.** The version is reported (`syscribe sysml`, MCP
  `sysml_submodels`) from a constant in `sysmlv2::report`, and a test reads the pin from
  `crates/syscribe-model/Cargo.toml` and fails when they differ, so the upgrade cannot land without
  the report following.
- **`include` maps for the reference form.** The earlier "no resolvable target" statement is
  refined: 0.54 exposes the *simple name* in `include X;`. That name is resolved innermost-scope-first
  against the ingested use-case elements and stored in `includes:`; an unresolved name is counted in
  `W543` as `include`. The qualified and declaring forms stay unparsed by 0.54.
- **Attribute values.** A literal `= v [unit]` maps to `value:`/`unit:` on the `Attribute`; other
  expressions are intentionally not mapped (a `value:` stays a literal).
- **Report accuracy.** `syscribe sysml`/`sysml_submodels` take their per-file unmapped counts from
  the ingestion pass itself, so unresolved package-level `satisfy` (and `include`) counted by `W543`
  now also appear in the report. No code is added or changed.

## Addendum: named steps, standard-library tables, compound units (REQ-TRS-SYSMLV2-060..066)

- **Named control steps are a Syscribe convention over 0.54.** The pinned parser gives
  `if`/`while`/`loop`/`for`/`assign`/`terminate` no name field, so a declared name cannot be read off
  the statement. The faithful SysML spelling of a named step is an action usage owning the statement,
  `action navigate { for w in ws { … } }`. Ingestion recognises exactly that shape (no typing,
  subsetting, redefinition or accept/send clause; one statement in the body) and gives the entry the
  usage's name; every other nested action usage stays a `PerformAction`. A named step leaves the
  synthesized-name counters alone, so existing positional names are stable.
- **No full library import.** The existing built-in tables (`ScalarValues`/`Base` members, the ISQ
  quantity and SI unit dimension tables, the standard-library package list) are completed and
  extended, and a compound unit expression derives its dimension from the same table. Unknown names
  keep their prior handling (strict for the two closed packages, lenient for open library packages).
- **Compound units.** The 0.54 lexer reads `[N*m]` as one token but `[N * m]` as an operator
  expression, which ingestion used to drop silently; both now store the whitespace-free text, and
  export writes the expression form rather than a quoted name.
- **`W544`** is a plain advisory on ingested multiplicity text; it does not evaluate non-literal bounds.

## Addendum: parser migration to 0.57.0 (REQ-TRS-SYSMLV2-073)

The deferred upgrade was executed as a behaviour-preserving migration, gated by the existing
`sysmlv2*` suites, the export round-trip tests and the repository ratchet, plus a differential run of
the old (0.54) and new binaries over every `.sysml` fixture under `qual/fixtures`, `examples/` and
`model/` (`sysml --json`, `export --ndjson`, `validate`, `export-sysml`: identical apart from an
unrelated ordering of one `W407`).

- **Design: the document is held in a scoped thread-local, not threaded through ~170 signatures.**
  Every name/reference/literal is a span handle readable only through the owning `ParsedDocument`.
  The converters are pure functions of the AST, so `ingest.rs` splits each parsed document into its
  movable root and an `Rc<ParsedDocument>` shell (source plus reference arena, empty root), stores the
  shell beside every merged body element, and installs it with `with_doc` for exactly the extent of
  one conversion (`convert_merged`, the satisfy lift, each probe). `dn`/`qr`/`qr_segments` and the
  `NameStr` helper read through it. This keeps the diff reviewable and makes a cross-file handle mix-up
  impossible by construction (two files merging into one package each convert under their own
  document; `names_resolve_against_their_own_file_when_packages_merge` locks it).
- **Expression renderer rewritten for the new shape.** `MemberAccess{base,member,separator}`,
  `Index`/`Bracket`/`Sequence` with a `SequenceExpressionList`, `FeatureRef`/`FeatureChainRef` ids and
  span-backed literals. `12.5 [kg]` is a `Bracket` over the literal (was `LiteralWithUnit`);
  `(a)`/`(a, b)` are both a parenthesised `Sequence`; a range renders `1..3` without spaces as before.
- **Doc/metadata re-homed.** `Doc` and `MetadataAnnotation` are `Annotating(AnnotatingMember)`
  members of every body; `@Name { k = v; }` bodies are `MetadataBody` (`Usage` redefinitions or
  `Definition` attribute usages). Only the element kinds that read an annotation on 0.54 still do.
- **Documented behaviour differences (all parser-driven, none lose data):**
  1. A bare package-level `attribute x : T;`, `port p : T;`, `item i : T;` is the usage it is in SysML
     v2 (`Attribute`/`Port`/`Item` with `typedBy:`); 0.54 read them as definitions (`supertype:`). A
     bare `interface` stays an `InterfaceDef`. This is what makes a package-level attribute value
     mappable.
  2. Constructs 0.54 rejected for the whole file (`W541`) now parse: a `view` inside a `part` usage
     (still not mapped as its own element), `then fork/join/decide/accept/send/if` successions (no
     edge is emitted for them), anonymous `fork;`/`join;`, a `variant` reference body.
  3. A placeholder guard such as `<conditional expression>` is no expression: 0.55+ rejects it, so the
     export comment reason is "does not parse" (0.54: "does not read back identically").
  4. `include use case v : V;` (declaring form) maps to nothing and is not counted; `include X;` is
     unchanged.
- **Test edits.** `sysmlv2_gaps` (literal-with-unit assertion now `Bracket` over a literal),
  `sysmlv2_ingest` (differences 1), `sysmlv2_views` (difference 2), `sysmlv2_behavior_export`
  (difference 3), `sysml_inspect` (version string). No behavioural expectation was loosened beyond
  these.
- **What the new parser now exposes that follow-up requirements can use:** `GuardedSuccession`
  (`first a if g then b`), `IncludeUseCase::target` for qualified references, an attribute `value` on
  package-level usages, `ActionUsage::via`/`to` and `TransitionAccept` `via`.

## Addendum: exploiting the 0.57 parser (REQ-TRS-SYSMLV2-074..076)

Three limitations recorded earlier in this ADR were upstream parser ceilings and are removed by the
migration. (1) The `guard:` of a `successionConnections:` entry had no ingestion slot, so the four
guarded successions of `model_sil` degraded to comments on export: 0.57 parses `first a if g then b;`
(`GuardedSuccession`), which is ingested into the existing native `guard:` sub-field and exported
only when it reads back identically; the ratchet budget drops to zero. (2) `include` was limited to
the simple-name reference form: a qualified target and the declaring form `include use case v : V;`
now both resolve through the same scoped lookup. (3) A bare package-level `attribute`/`port`/`item`
was read as a definition and its value was lost: it is now the usage it is, with `value:`/`unit:`.

## Addendum: native syntax for step fields, nested kinds, occurrences and dependencies (REQ-TRS-SYSMLV2-077..085)

Read against the 0.57 grammar, most of what `@SyscribeStep` carried has native syntax after all.
`accept x via p`/`send x via p to t` (`ActionUsage::accept`/`via`/`to`), `accept at/after/when e`
(`TransitionAccept::TimeTrigger`), `assign a.b := v` and `loop { } until c;` are parsed, so ingestion
and export now use them: `via`, `to`, `trigger`, `referent` and `until` are native, and the annotation
survives only as a deprecated read path plus the two cases with no syntax (`valueKind` of an assign,
a trigger beside a payload). `to` and the trigger kind `at` are additive native sub-fields. A
`while c { } until d;` has no native counterpart and keeps only its `while` condition. The 0.57
grammar also reaches views/viewpoints/renderings inside a `part` usage, names and multiplicities on
a succession, and `then fork/join/decide/accept/send/if`; these map to existing native elements and
fields, plus additive succession multiplicity sub-fields. `occurrence def`, `individual def`,
`occurrence`/`event occurrence` usages and named `dependency` have native element types and are now
ingested and exported. Not mapped, with the reason recorded in the guide: `actor` (no actor
element type, and the AST keeps only the identification), package-level `filter` (no native target),
`metadata` usages (the `metadata X about Y` form is ambiguous between name and type in the parser,
and generic `@X { }` annotations would need a `metadata:` lift and export), KerML declarations
(KerML semantics are not SysML structure), anonymous `dependency`, portion-kind occurrences, and a
`then fork` body.

## Addendum: metadata applications and the last small gaps (REQ-TRS-SYSMLV2-086..097)

The 0.57 AST represents every metadata application form (`@T { k = v; }`, `@n : T`, `#T;`, a
package-level `#T` prefix member, `metadata m : T about Y`, `@T about Y`), so the earlier reason for
leaving them unmapped — "the parser reads `metadata X about Y` as a name" — no longer holds: a usage
with no `:` typing has only one qualified name and the grammar's required typing makes it the type.
They are lifted into the format's own `metadata:` application list (spec 3.8) rather than a new
field: `type:` resolved innermost-scope-first to the ingested `MetadataDef`, tagged values typed from
their literals, and two additive reserved keys — `name:` for a declared usage name and `about:` for a
target that did not resolve — which `metadata_applications` skips so the existing `E317`/`E318`/`W045`
rules apply unchanged. A resolvable `about` target receives the entry itself; an unresolved one stays
on the holder and is the one case still counted in `W543`. `@Syscribe*` stays a separate, fixed
channel. Export writes `@T { k = v; }` with double-quoted strings and bare numbers/booleans, so the
lift is a round trip. The one form the parser drops outright (a `#T` prefix inside a definition body)
is documented, not mapped.

The remaining small items each had an additive native slot after all: `untilCondition:` on a
`while` loop (keeping both conditions), `parameters:` on a control node (the pins of `fork f { in a; }`),
`typedBy:` on a succession entry, `successionConnections:` on `PartDef`/`Part` (structural
successions), `isPortion`/`portionKind` on an occurrence usage (already in spec 3.2), a synthesized
`dependency_N` name (the same convention as `accept_N`/`if_N`), and the anchor package's `aliases:`
for a root-level alias. Each is written back by `export-sysml` under the same read-back-identically
rule. An expression payload (`send new Cmd() via p`) is now written unquoted when it re-parses and
renders back identically, so the quoted-name form is reserved for genuine restricted names.

Deliberately unmapped, with the reason recorded in the guide's §6 and counted by `W543`:
package-level `actor` (no actor element type and the AST keeps only the identification) and
`filter` (no native target — `filter:` exists only on views), KerML declarations, a bare root-level
member other than `alias` (the files' packages are the anchor's members; a definition outside any
package should be wrapped in one), and the unresolved forms of `satisfy`/`include`/`about`.

## Addendum: bare root-level members merge under the anchor (REQ-TRS-SYSMLV2-098)

The previous addendum left a definition or usage declared outside every `package` unmapped ("no
package of its own to merge under; wrap it in a `package`"). That reasoning was incomplete: the
anchor package *is* the package every file's root-level content belongs to. `REQ-TRS-SYSMLV2-007`
already makes each file's `package`s the anchor's members, and the 0.57 AST carries a root-level
member as the very same `PackageBodyElement` a package body carries (`RootElement::Member`), so
treating the file root as the anchor package's own body is the one consistent reading — the
alternative of fabricating a per-file package would invent a namespace the author never declared
and would split same-named members across files instead of merging them. Root-level content
therefore flows through the same merged-package path as a package body: definitions and usages
become `<anchor>::X`, a `#T` prefix applies to the next member, a `satisfy` lifts, a metadata
application lifts onto the anchor's own `_index.md` element (resolved the same innermost-scope-first
way), a `doc` comment appends to its documentation, and a named `alias` keeps its
`REQ-TRS-SYSMLV2-095` lift — now as a plain consequence of the general rule rather than a special
case. `export-sysml` writes an `<anchor>::X` back as a direct member of the anchor package's body,
so the round trip holds. `W543` stops counting `root-level member`; a root-level member counts
under exactly the kind it would count under inside a package.

## Addendum: the section 6 audit — usage prefixes, calc usages, qualified-name packages (REQ-TRS-SYSMLV2-099..100)

Reading every remaining line of the guide's §6 against `ingest.rs` and the 0.57 AST found two
statements that were not true and two members that vanished without a count.

The parser does *not* drop a `#T` prefix inside a definition body. It keeps it in one of two shapes:
as an extension keyword on the usage's own occurrence prefix (`part`, `item`, `port`, `connection`,
`occurrence`, `constraint`, `view`, analysis case — the kinds whose prefix is an
`OccurrenceUsagePrefix`), or as a bodiless `#T` member immediately preceding the usage (`attribute`,
`action`, `state`, `interface`, `requirement`, `flow`, `allocation`, a `ref` usage). Ingestion was
dropping both. The same `{type: T}` entry a package-level `#T part def B;` already receives is the
sound target, so both shapes now lift onto the prefixed usage, wherever it is declared. The prefix
on a member that becomes no element (an `actor`, a `ref`) is dropped, as before, and said so.

An anonymous `alias` is a parse error in 0.57, so "anonymous alias" was never a reachable `W543`
kind; the only reachable `alias` count was an alias inside a package declared with a *qualified*
name (`package A::B { }`), a shape the parser accepts and the language gives no meaning to. Such a
package was treated as anonymous and its whole body vanished, uncounted. There is no sound mapping
(nesting `A` → `B` would invent a declaration the author did not write), so it is now counted once
as `qualified package` and its members stay out. A package-level `calc estimate [1];` (a usage
shape the parser cannot read as a `calc def`) had a converter already used inside part bodies and
simply no package-level dispatch arm; it now maps to `Calculation`.

The audit also found the §6 preamble over-claiming that every body member has a native target.
`W543` counts package-level members only; inside a mapped definition's body, members outside the
mapped set (`ref`, `bind`, `assert constraint`, `exhibit`, a nested `package`/`alias`/`import`/
`metadata def`, a requirement's `require`/`frame` constraints, ...) are skipped silently. That
is an accepted limit — counting body members would make `W543` fire on nearly every realistic
submodel for content the format cannot carry — and the guide now says so instead of denying it.
Every other §6 line checked out: `actor` keeps only its identification in the AST, a package-level
`filter` scopes imports, KerML declarations are below SysML structure, an unresolved `about`/
`satisfy`/`include` target has nothing to attach to, a `rep` has no native field, and the
`other package member` relationship kinds have no package-level owner in the format.

## Addendum: parser migration to 0.62.0 (REQ-TRS-SYSMLV2-073)

The pin moved from 0.57.0 to 0.62.0 (commit 2daa0a4f, owner request), porting the breaking AST
changes of 0.58–0.62 (`docs/MIGRATION_0_62.md` upstream): usage typing as `TypingRelationship`,
`StateActionUsage` (`Perform`/`Reference`) for entry/do/exit, required multiplicity `upper`,
`ConnectorPart::{Binary, Nary}` (an n-ary `connect (a, b, c);` becomes one `connections:` entry with
three `ends:`), `NamedTimeTrigger`, `then while/loop/for`, per-clause `references`/`crosses`, and new
body-enum variants. The gate was the same as for 0.57: every `sysmlv2*` suite and export round trip,
plus a per-element comparison of the 0.57 and 0.62 ingest of the SysML-v2-Release corpus.

- **Measured.** The release corpus loads 249 of 252 files without `W541` (221 on 0.57; `W541` 62 →
  5); 4408 elements (4387), none of the 0.57 elements lost; the authoring-benchmark ceiling is
  unchanged at 0.882; `examples/sysmlv2-submodel` is unchanged.
- **Newly read, mapped as the older form is:** `perform` in action usages, `return <expr>;` in calc
  and constraint definitions, loops after `then`, more members of interface, action, connection and
  view bodies, cases and concerns in parts.
- **Newly parsed, not mapped, counted in `W543`:** reference/cross subsetting (no format field;
  `subsets:` would export back as `:>`), packages nested in bodies, extended (user-keyword) usages,
  structure members of state bodies, action statements in case and constraint bodies, and the rest
  listed in GH #577. `W543` rose from 169 to 189 on the corpus for this reason.
- **Documented behaviour differences (parser-driven):**
  1. An allocation's ends are the subsetted elements (`torqueGenerator`/`powerTrain`), not the
     end-feature names, which named no element.
  2. A namespace-level `calc ms : MassSum;` is a `Calculation` typed by `MassSum` (0.57: a
     `CalculationDef`).
  3. Junk text 0.57 left in some constraint expressions and bodies is gone.
  4. A named `terminate` node keeps its declared name (0.57: a `PerformAction` plus an anonymous
     `terminate_1`).
- **Export changes (0.62 rejects what was written before):** a final sub-state is
  `transition first s then done;` (0.59 removed `final x;`; the reader maps exactly that anonymous,
  unguarded transition back to `isFinal: true`); a qualified behaviour reference is `entry M::Open;`;
  a non-public import is `private import`; `verifies:` sits inside `objective { verify X; }`; a
  reserved word used as a name (`via`, `state`, `derived`, `standard`) is quoted.
- **The bare-`redefines` respelling stays.** 0.62 still rejects a keyword `redefines x = …;` member
  in definition bodies (GH #569); `respell_bare_redefines` also matches 0.62's
  `recovered_attribute_body_element` diagnostic. It goes when an upstream release accepts the form.


## Addendum: operation calls, `after:`, call timeouts and loops with no `loopKind` in export (REQ-TRS-SYSMLV2-109)

GitHub #572: `export-sysml` degraded four step forms to comments, so the GH #365 worked example
(`model_gti`'s `Behavior::ReportFault`) sat outside the export ratchet. Each is now written in the
most native form the 0.62 parser reads back identically, and the Syscribe-only remainder travels in
the step's `@SyscribeStep` annotation — the channel the 0.57 addendum kept for fields with no syntax,
widened by four keys rather than a second annotation type:

- **Operation call.** SysML v2 has no operation; a call is the step typed by the operation it calls
  (`action latch : Supervisor::enterFault { in reason = 7; }`, a send `send logFault : EventLog::record
  { in code = 7; }`), the arguments as `in` bindings, plus `operation = '…'` (and a perform's `to`/`via`)
  in the annotation. Ingestion takes `operation:` from the annotation and drops the typing or payload
  type that only restates it, so a SysML-only tool sees an ordinary typed action and Syscribe gets the
  call back. Operations themselves (`operations:`) are still not exported.
- **`after:`.** A payload-less accept is the native `accept after <d>` time trigger with the duration as
  authored in the annotation (read back as `after:`, not as a `trigger:`); beside a payload there is no
  syntax, so the annotation alone carries it, as it already did for a trigger beside a payload.
- **`timeout:`.** No SysML v2 counterpart; the annotation carries it. It is not dropped.
- **Loops.** No `loopKind` is the format's `while` default and is written `while c { }` (`loop { }`
  without a condition); the read-back spells the kind out, the one difference from the authored entry,
  and an equal value. `isParallel` has no syntax and travels in the annotation.

The ratchet now also exports `model_gti`'s actions (its state machines still degrade and stay out).

## Addendum: body members 0.62 parses, mapped or counted (REQ-TRS-SYSMLV2-110)

GitHub #577: after the 0.62 migration several body members were counted in `W543` although Syscribe
has a target for them, and some were still dropped with no count. A member is now mapped only where
the target round-trips through `export-sysml` (the exporter already writes an element's children,
packages included, inside its body, and the 0.62 parser reads them back there); everything else is
counted under its own kind.

- **Mapped.** The usages of the outermost state's body are its children (a sub-state is a
  `subStates:` entry and owns no elements, so usages there are counted as `sub-state member`). A
  package in an action, part, state, occurrence or requirement body is a `Package` owned by that
  element — the same element a package directory under the element's directory is; the format never
  restricted a package's owner to a package. Behavioural and case variants are usages with
  `isVariant`/`variantOf`, as part variants are. `action n while/loop/for` keeps `n`. The usages of a
  case, occurrence, connection and view body are children; an occurrence's `perform` is `performs:`,
  a connection def's `end` features are `ends:`.
- **Counted, no target.** Reference and cross subsetting (also on step, loop-node, perform, flow,
  subject, end and literal declarations); allocation end-feature names and n-ary allocation ends; a
  `variant perform`; a bare `variant name;` that names no sibling usage (or a qualified path), and the
  body of one that does (a bare variant naming a sibling usage marks it `isVariant`, GH #613);
  action-body statements in case and constraint bodies;
  a constraint body's features (the exporter writes a constraint's children after its expression, which
  does not read back); flow and allocation body members; an interface usage's `end port`.
- **Open, for the owner.** A field for reference/cross subsetting, for allocation end names and for
  n-ary allocations would let those map; none was invented here.

## Addendum: `references:`/`crosses:` and `loopKind: loop` (REQ-TRS-SYSMLV2-111, REQ-TRS-FMT-006)

GitHub #580 records the owner's decisions on the open points of the #577 addendum.

- **Reference and cross subsetting are usage fields.** `references X` / `::> X` is `references: [X]`
  and `crosses X` / `=> X` is `crosses: [X]` on the usage, beside `subsets:`. Ingestion fills them on
  every usage that becomes an element and no longer counts those clauses in `W543`; `export-sysml`
  writes each target with its own keyword (`references X`, `crosses X`), never as `:>`, so the
  read-back is identical. They resolve like `subsets:` (`E112`; a feature-chain target is checked by
  its first segment), are `W047` on a non-usage and are structural graph edges and suspect-tracked
  links, as `subsets:` is. A clause on a declaration that becomes an entry (a `subActions:` step, a
  loop node, a `perform`, a guarded succession, a subject, an `end` or literal declaration) or nothing
  (an anonymous usage) has no slot and stays counted.
- **`loopKind: loop` is native.** The bare `loop { … }` that ingestion already read into
  `loopKind: loop` is part of the format's vocabulary (REQ-TRS-FMT-006), so an ingested model no longer
  fails `E117` on it.
- **Unchanged.** Allocation end-feature names and n-ary allocations stay counted in `W543`.

## Addendum: constraint, calc, requirement and action body members (REQ-TRS-SYSMLV2-112)

GitHub #581 breaks down the largest `W543` kinds after #577/#580 and maps the ones that have a faithful
target that round-trips through `export-sysml`; no format field was added.

- **Exporter order.** A constraint or calc result expression must be the last member of its body, and
  the exporter wrote it before the element's children, which then did not read back. Children are now
  written first, so the features, part usages and named nested constraints of a constraint body, and the
  features, nested calcs and constraints of a calc body, are that element's children.
- **Existing fields reused.** A named `assert [not] constraint` is a child `Constraint` with
  `isAsserted`/`isNegated` (the exporter already wrote both; ingestion never read them). `first start
  then s;` in a state body is `isInitial: true` on `s`, which `entry; then s;` already produced. A named
  `event occurrence` in a port body is a child `EventOccurrence`. A keyword-less package member is a
  package `Attribute`, as the same declaration in a part body is (GH #555).
- **Bodies that dropped members without a count.** Requirement, calc and action bodies now map their
  usages as children (as part, case and state bodies do) and count the rest under their own kinds
  (`require constraint`, `frame`, `concern`, `calc action member`, `bind`, `action body metadata`, …).
- **Exporter bugs fixed.** An `Attribute` that redefines a feature is no longer given a type inferred
  from its value (`:>> x = 5;` wrote `attribute x : ScalarValues::Integer :>> x = 5;`; REQ-TRS-FMT-004
  gives it the redefined feature's type), and a calc's `returnType:` is no longer reported as dropped
  when its `return` parameter is written.
- **Open, for the owner.** A kindless `ref` usage (`ref x : T;`, `in ref x : T;`, `ref :>> x;`) and the
  action-flow statements of a case body (`first`, `then action`, `fork`/`join`, `then done`) have no
  element or field to map to; both stay counted pending a format decision. `require`/`assume`
  constraints in requirement bodies stay counted: `requires:`/`assume:` exist, but the exporter writes
  an anonymous entry with an invented name.

## Addendum: kindless `ref`, case action flow and anonymous `require`/`assume` (REQ-TRS-SYSMLV2-113, REQ-TRS-FMT-007)

The owner decided the three open points of the previous addendum in GitHub #581.

- **Q1, kindless `ref`.** A named kindless `ref` usage, or one that redefines a feature, is an `Attribute`
  with `isReference: true`. The attribute carries the type, direction, redefinition, subsetting,
  multiplicity and value. A value that is not a literal is kept as its expression text. The exporter
  writes it as `[dir] ref name …` with no `attribute` keyword, and as `ref :>> name …` when it redefines
  a feature of its own name, so it reads back the same.
- **Q2, case action flow.** The `ActionDef` action-flow fields `subActions:`, `controlNodes:` and
  `successionConnections:` are part of the format on the eight case types (REQ-TRS-FMT-007). They are
  checked as on an `ActionDef` but never as executable. Ingestion reuses the action-body step walker,
  and the exporter reuses the action-body writer after the subject, actors and objective. Two
  succession corrections came with this, and they apply to action bodies too. A bare `first start;`
  names the source of the next `then`. A `then x;` no longer moves that source, as SysML v2 §7.17.4
  requires.
- **Q3, `require`/`assume`.** `require constraint { … }` and `assume constraint { … }` in a requirement
  body are `requires:`/`assume:` entries without a `name:`. The exporter writes such an entry anonymously
  instead of inventing `assume1`; a named entry keeps its name.
- **Intentionally counted.** The following stay counted in `W543` by the owner's decision:
  - `frame` and `concern` in a requirement body;
  - successions in interface and occurrence bodies;
  - a `require`/`assume` member with a doc or in the reference form;
  - the succession to a `then include`;
  - an anonymous or prefixed `ref`.

  These are not pending work.

## Addendum: executable transition fields in export (REQ-TRS-SYSMLV2-114)

GitHub #579: `export-sysml` degraded 55 state-machine entries of `model_gti` to comments: transitions
with `accept: {…, as:}`, `accept: {after:}`, `effect: {send:, via:, payload:}`, `assign:` or
`internal: true`, and two `{send, via}` entry actions. Each is now written in the most native form the
0.62 parser reads back identically, and the rest travels in `@SyscribeStep` inside the transition's own
body (`TransitionUsage` owns an action body), the channel the GH #572 addendum widened, rather than a
second annotation type:

- **Native.** `accept s : T via p` (the payload's name is the `as:` binding), `do send new T(k = e) via
  p` and `entry send new T() via p;` (the executable send), `do assign x := e`, and for a send with
  assignments or several assignments `do action { send …; then assign …; }`, ordered as the machine runs
  them. A unit after a number in an expression is bracketed (`230 [SI::V]`).
- **Annotated.** SysML v2 has no internal transition, so `internal: true` is a transition back to its
  own source with `internal = 'true'`; another SysML tool reads it as a self-transition, which also
  runs the state's exit and entry actions. `after`/`when` keep the authored duration or condition
  beside the native time or change trigger, as the GH #572 addendum does for an accept step. `assign`
  keeps the authored statements: ingestion reads `assign:` only from the annotation, so a `do assign`
  in SysML from elsewhere, whose machine declares no `variables:`, keeps its earlier display-only
  reading instead of raising `E884`. A guard keeps its authored text there only when a unit made the
  native spelling differ.
- **Not exported.** A feature-parameter placeholder (`{{Features::GridProfile.overVoltagePu}}`) is
  template text bound per Configuration and has no SysML v2 form; its transition stays a comment with
  that reason. Seven transitions of `model_gti` are left so; the ratchet counts them apart from its
  budget of 0, which now covers the whole of `model_gti`. How to export one is an owner question.
  (Decided by the owner, see the next addendum.)

## Addendum: feature parameters, variables and the initial effect in export (REQ-TRS-SYSMLV2-114, REQ-TRS-SYSMLV2-115)

The owner decided the open points of the previous addendum in GitHub #579 (2026-12-18):

1. **Feature-parameter placeholders** in a guard or `after:` are written as the feature reference they
   name, `Features::GridProfile.overVoltagePu` (the `FeatureDef`'s qualified name, then the parameter by
   feature chaining, which the 0.62 parser reads as a feature-chain expression; a unit after it is
   bracketed, `Features::GridProfile.clearingMs [ms]`), with the authored text in the transition's
   `@SyscribeStep`, so ingestion reads it back exactly. The ratchet is a plain budget of 0 over the whole
   of `model_gti`; nothing is counted apart. The export does not write the feature model (`FeatureDef`
   and `FeatureModel` are `// skipped:`), so another SysML tool sees the reference unresolved.
2. **Internal transitions** stay as decided: a self-transition with `internal = 'true'`.
3. **Variables and the initial effect.** An executable machine's `variables:` are attribute usages of
   the state def (`attribute x [: T] = 0 [SI::V];`), each marked as a variable by `@SyscribeStep {
   variable = 'true'; }` in its body, which also carries `unit` and, when the native value would not
   read back, the authored `value`. Ingestion reads an attribute as a `variables:` entry only when it
   carries that marker, so a plain attribute of a state def in SysML from elsewhere keeps its reading as
   a child `Attribute` (the same gate as `assign:`). SysML v2 has no effect on the initial transition
   (`EntryTransitionMember` is `then S;` or `if g then S;`, and the 0.62 parser has no body on `then
   S;`), so `initialEffect:` travels as JSON in `@SyscribeStep { initialEffect = '…'; }` in the state
   def's body after that `then`. An `ActionDef`'s or `Action`'s `variables:` take the same marked
   attribute form in the action body (GH #582). A variable or initial effect that would not read
   back is a `// dropped:` line, never a silent drop.
