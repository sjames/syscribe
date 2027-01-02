# Native SysMLv2 Submodels

`GUIDE · SYSMLV2-SUBMODEL`

A team or tool ecosystem may already hold real content in standards-track SysML v2 textual
notation. **Native SysMLv2 submodels** let a directory inside the model tree be authored in that
notation directly, parsed in-process, and merged into Syscribe's graph as first-class
elements — so a native `Requirement`/`TestCase`/`FeatureDef` can reference SysMLv2-authored
content, and vice versa, exactly as it would a hand-authored Markdown element (`ADR-SYS-SYSMLV2-001`).

Everything here is **opt-in**: a model with no `sysmlSubmodel: true` package behaves exactly as
before, and none of this runs.

This is **read-only ingestion**. The `.sysml`/`.kerml` subtree stays authoritative and is edited
by its own native tooling — Syscribe never writes into it.

Unlike [stdio-subprocess foreign-format plugins](stdio-plugins.md) (a separate, third-party-plugin
mechanism), this is a dedicated, always-on **native** subsystem: there is no `[plugins.<alias>]`
config, no alias, and no plugin process to spawn.
`sysml-v2-parser` (the crate doing the parsing) is a trusted, compile-time Rust dependency, not
arbitrary executable code — see `ADR-SYS-SYSMLV2-001`'s sub-decision 1 for why that distinction
matters enough to warrant a separate mechanism instead of a third `[plugins.<alias>]` engine
variant.

---

## 1. Marking a package — `sysmlSubmodel: true`

```yaml
---
type: Package
name: PropulsionSubsystem
sysmlSubmodel: true
---
```

Every `.sysml`/`.kerml` file anywhere in that directory's subtree — however nested — is parsed as
native SysML v2/KerML textual notation instead of Markdown+YAML frontmatter. The package's own
`_index.md` remains a normal native element (name, doc body, containment tree entry). Nested
subdirectories inside the marked subtree carry **no namespace meaning of their own** — a stray
`_index.md` found anywhere inside is excluded and reported as `W540`, not processed as a package.

`syscribe init --sysml` creates such a package (`Design`, with a first `.sysml` file) with a new model, and
the agent instructions generated for a model that has one (`agent-guide`, `init --harness …`) say how to
work in it. In an editor, the language server serves these files: findings on the name they report, go to
definition, find references and completion of requirement ids after `satisfy`/`verify`
(`syscribe help lsp`; the VS Code extension from 0.3.0).

Hand-authored `.md` element files may coexist alongside `.sysml`/`.kerml` content in the same
directory — both are parsed normally and contribute to the same package's namespace. This is not
forbidden; it's the expected shape when a team is migrating content gradually, or keeping some
elements (an `ADR`, a `TestPlan`) natively Markdown-authored right next to the SysML v2 source
they document.

## 2. What's ingested

Every element's qualified name is `<owning Syscribe package qname>::<SysML v2 fully-qualified
name>`, resolvable by every cross-reference kind — `derivedFrom:`, `satisfies:`, `verifies:`,
`Allocation` — exactly like a hand-authored element.

**Multi-file merge.** If two `.sysml`/`.kerml` files in the same subtree both declare pieces of
the same SysML v2 package, they merge into **one** namespace before qname assignment, rather than
colliding or duplicating:

```sysml
// Structure.sysml
package Propulsion {
    part def RotorAssembly;
}
```

```sysml
// Interfaces.sysml — same package, different file
package Propulsion {
    part def Drone {
        part rotorConfig : RotorAssembly;
    }
}
```

Both resolve under `PropulsionSubsystem::Propulsion::*`.

**Full-grammar parsing, fixed-set mapping.** The parser accepts the complete SysML v2/KerML
textual grammar — a file never fails to parse solely because it contains a construct outside the
mapped set. Only a fixed set of element kinds is synthesized into first-class,
cross-referenceable `RawElement`s:

`Package`, `Part(Def/Usage)`, `Attribute(Def/Usage)`, `Port(Def/Usage)`,
`Connection(Def/Usage)`, `Interface(Def/Usage)`, `Item(Def/Usage)`, `Requirement(Def/Usage)`,
`AllocationUsage`, `variation`/`variant` membership, — as of `REQ-TRS-SYSMLV2-018`/`-019` —
`State(Def/Usage)`/`Action(Def/Usage)` (§14, below), — as of `REQ-TRS-SYSMLV2-020`/`-021`/
`-022` — `View(Def/Usage)`, `ViewpointDef`, `ViewpointUsage`, `Rendering(Def/Usage)` (§15, below),
— as of `REQ-TRS-SYSMLV2-023` — `ConcernDef`/`Concern` (§16, below), — as of
`REQ-TRS-SYSMLV2-024` — `FlowDef`/`Flow` (§17, below), — as of `REQ-TRS-SYSMLV2-025` —
`EnumerationDef`/`Enumeration` (§18, below), — as of `REQ-TRS-SYSMLV2-026`/`-027`/`-028` —
`CaseDef`/`Case`, `AnalysisCaseDef`/`AnalysisCase`, `VerificationCaseDef`/`VerificationCase` (§19,
below), — as of `REQ-TRS-SYSMLV2-029` — `AllocationDef` (§20, below), and — as of
`REQ-TRS-SYSMLV2-033`..`-036` — `ConstraintDef`/`Constraint`, `CalculationDef`/`Calculation`,
`UseCaseDef`/`UseCase` and package-level `doc` (§22, below).

Also, as of `REQ-TRS-SYSMLV2-083`/`-084`: `OccurrenceDef`, `IndividualDef`, `Occurrence`,
`EventOccurrence` and a named `Dependency` (§29); and as of `REQ-TRS-SYSMLV2-086`..`-096`: metadata
applications into `metadata:`, anonymous dependencies, portion-kind occurrences, root-level
aliases, and the last behaviour-body slots (§30); and as of `REQ-TRS-SYSMLV2-098`: every bare
root-level member of a file, merged under the anchor package (§31); and as of `REQ-TRS-SYSMLV2-099`/`-100`:
`#T` prefixes on usages wherever they are declared, and package-level `calc` usage shapes (§32); and
as of `REQ-TRS-SYSMLV2-112`: the usages of constraint, calc, requirement and action bodies, named
`assert constraint` members and keyword-less package members (§39).

A construct outside that set — `actor`, package-level `filter`, KerML declarations
and similar (the full list with the reason for each is in §6) — parses without error but
contributes **nothing** to the graph: no element, and only the per-file advisory `W543`, the same
way a native Markdown model has no way to express content that isn't frontmatter or documentation
body. Parse-broad, map-narrow.

```sysml
package Propulsion {
    part def MappedPart;          // becomes SysML2::Propulsion::MappedPart
    actor UnmappedActor;          // parses fine, contributes nothing (W543)
}
```

## 3. Cross-references

Three directions are supported, all reusing existing, unmodified Syscribe machinery — no new
resolution logic, no new gating logic.

### `satisfy`/`verify` → a native `Requirement`

A SysMLv2 element's native `satisfy`/`verify` relationship can target a native Syscribe
`Requirement`, by its quoted `REQ-*` stable id (SysML v2's quoted-name syntax, needed because a
bare SysML v2 identifier cannot contain a hyphen) or by its Syscribe qualified name:

```sysml
part def RotorAssembly {
    satisfy 'REQ-DRONE-ENDUR-001';                      // quoted-id form
}

part def Drone {
    satisfy Requirements::'REQ-DRONE-THRUST-001';       // qualified-name form
}

requirement thrustCheck {
    verify 'REQ-DRONE-VERIFY-001';                      // verify keyword
}
```

The mapper carries the target string verbatim into the synthesized element's
`satisfies:`/`verifies:` field; resolution uses the existing id-or-qname resolver unchanged. An
unresolvable target is the same dangling-reference finding already raised for any other
unresolved `verifies:` (`E102`) or `satisfies:` (`E114`; `E512` in a `[repos]` model).

### Suspect links on SysML v2 elements

An element read from a `.sysml`/`.kerml` file has no `.md` of its own, so the baselines of its
links (a `satisfy`, an `@SyscribeImplementedBy` `path#symbol`, …) are stored on the
`sysmlSubmodel: true` package's `_index.md`, under `elementBaselines:` keyed by the element's
qualified name (GH #573, `REQ-TRS-SUS-LINKS-009`):

```yaml
elementBaselines:
  "PropulsionSubsystem::Propulsion::RotorAssembly":
    REQ-DRONE-ENDUR-001: "blake3:…"
```

`suspect accept <element> <target>`, `--all` and `--all-unbaselined` write there; `validate`
reports a changed target as `W090` (on the `.sysml` file) and `suspect list` reads the same map. An
entry for a qualified name the submodel no longer contains is `W097`.

The link provenance of such an element (who asserted a link and who reviewed it, `linkProvenance:`)
lives on the same `_index.md`, under `elementLinkProvenance:` keyed by the element's qualified name
(GH #575): `link-review record`/`accept`/`ingest` write there, and `require_reviewed_links`,
`link-review list` and `show` read there. An entry for a qualified name the submodel no longer
contains is `W097` too.

### A native `TestCase` → a SysMLv2 element

A native `TestCase`'s existing `verifies:` field resolves against the qname index of any ingested
SysMLv2 subtree, so a `TestCase` can verify a SysMLv2-authored element the same way it verifies a
native `Requirement`:

```yaml
---
type: TestCase
id: TC-DRONE-ROTOR-001
name: "Rotor assembly spins up to rated speed"
status: draft
testLevel: L3
verifies:
  - PropulsionSubsystem::Propulsion::RotorAssembly
---
```

This widening is scoped to elements that actually came from SysMLv2 ingestion — a hand-authored
native element of the same kind (a plain `PartDef`) is still rejected exactly as before.

### `@SyscribeFeature` → a `FeatureDef`

Variability/feature-model semantics have no equivalent construct in vanilla SysML v2, so a
`variation`/`variant` element uses SysML v2's own standards-compliant metadata-annotation
extension point to reach one:

```sysml
variation part def RotorConfigChoice {
    variant part quadConfig : RotorAssembly {
        @SyscribeFeature {
            featureId = 'FEAT-ROTOR-QUAD';
        }
    }
}
```

`featureId` lifts straight into the synthesized element's `appliesWhen:` — the exact field a
native element's `appliesWhen:` already populates — so `feature-check --deep`/`validate
--config`/`configure` reason about it identically to a native element, with **no solver
changes**. A `variation`/`variant` with no `@SyscribeFeature` annotation is ingested normally as a
purely structural element; it simply doesn't participate in the feature-model graph. An
unresolvable `featureId` is the same `E209` already raised for any other unresolved `appliesWhen:`
reference.

The annotation is not limited to variants (`REQ-TRS-SYSMLV2-118`). It gates whatever its body belongs to,
wherever the native format accepts `appliesWhen:`:

```sysml
state def AutoCloseStates {
    @SyscribeFeature { featureId = 'Features::AutoClose'; }   // the machine exists only with the feature
    state idle;
}

package Extras {
    @SyscribeFeature { featureId = 'Features::AutoClose'; }   // the package and everything in it
    part def Lamp;
}

part def GarageDoor {
    part motor : Motor;
    part closer : Closer {
        @SyscribeFeature { featureId = 'Features::AutoClose'; }
    }
    connect motor.status to closer.status {
        @SyscribeFeature { featureId = 'Features::AutoClose'; }   // the connection goes with the part
    }
}
```

- **Elements.** A part, item, port, attribute, action, state, interface, connection, requirement,
  constraint, calculation, case or view definition or usage, and a `package`, take the condition as their
  `appliesWhen:`.
- **Connections.** In the body of a `connect a to b { … }` statement or of a named `connection n connect a
  to b { … }`, it becomes `appliesWhen:` on the `connections:` entry of the owning part. A connection to a
  gated part needs the same condition: without it the product that lacks the part has a connection to
  nothing (`E127`).
- **`featureId` is an expression.** `'Features::A and not Features::B'` is read like any `appliesWhen:`.
- **Never silent.** An annotation that becomes no `appliesWhen:` is counted in `W543` as `@SyscribeFeature
  with no effect`, for example in an `enum def`.
- **Sub-states and transitions** (since 0.70.0). In the body of a `state` inside a state machine, or of a
  transition (`accept Done then closed { @SyscribeFeature { … } }`), it becomes `appliesWhen:` on that
  `subStates:` or `transitions:` entry. A transition to a gated sub-state needs the same condition, or the
  product without the feature reports `W076` ([State machines](state-machines.md#behaviour-that-only-some-products-have)).
- **Export.** `export-sysml` writes an element's and a connection's `appliesWhen:` back as this annotation,
  so the exported text read as a submodel carries the same conditions.

### `@SyscribeDomain`/`@SyscribeIntegrity`/`@SyscribeShortName`/`@SyscribeImplementedBy` → fixed fields

A fixed, named set of four `@Syscribe*` metadata annotations lift onto a `part def`/`part`
(including a `variant part` usage) exactly like `@SyscribeFeature` does, into the fields a
safety-relevant architecture needs most and that have no expressible form in real `.sysml` text
otherwise (`REQ-TRS-SYSMLV2-008`):

```sysml
part def CarSafetyServices {
    @SyscribeDomain {
        value = 'software';
    }
    @SyscribeIntegrity {
        asil = 'B';
    }
    @SyscribeShortName {
        value = 'car-safety-services';
    }
    @SyscribeImplementedBy {
        path = 'services/car-safety-services/';
    }
}
```

| Annotation | Field lifted | Existing validation reused |
|---|---|---|
| `@SyscribeDomain { value = '...'; }` | `domain:` | E303, E315, E313 |
| `@SyscribeIntegrity { asil = '...'; }` | `asilLevel:` | E010, E841–E843, W808 |
| `@SyscribeIntegrity { sil = ...; }` | `silLevel:` (bare integer, not quoted) | E009, W006, E841–E843, W808 |
| `@SyscribeIntegrity { pl = '...'; }` | `plLevel:` | — (format-checked only on `SafetyGoal` today, via `E837`; on a `part def`/`part` it's carried but unvalidated — same as a hand-authored one) |
| `@SyscribeShortName { value = '...'; }` | `shortName:` | — (display only) |
| `@SyscribeImplementedBy { path = '...'; }` | `implementedBy:` | W023 |

Every field lifted here already exists on the frontmatter schema and is already validated for a
hand-authored element (to whatever extent the existing validator actually checks that field on a
`PartDef`/`Part` — the "reused" column above is exact, not aspirational) — the mapper's entire job
is writing the same field a `.md` file would; **no validator changes** exist for this, exactly
like `@SyscribeFeature`. Note in particular that `W701` (integrity level should imply a
`verificationMethod`) is scoped to `type: Requirement` in the existing validator, so it never
fires here — not on a SysMLv2-lifted `PartDef`, and not on a hand-authored one either.
`@SyscribeIntegrity` may carry any of its three keys; more than one present on the same
annotation isn't specially rejected by the mapper — both fields are simply written, and the
pre-existing `asilLevel`/
`silLevel` mutual-exclusion warning (`W006`) fires on them exactly as it would for a hand-authored
element carrying both. A `part def`/`part` with none of these annotations is unaffected — no
regression versus today's behavior.

### Doc-comment `@Syscribe*:` directives on `interface def`/`port def`/`connection def`

The `@Name { field = value; }` annotation form above depends on a real `MetadataAnnotation` AST
node — and `InterfaceDefBodyElement`, `PortDefBodyElement`, and `ConnectionDefBodyElement` carry no
such variant at all in the vendored `sysml-v2-parser` grammar (confirmed by direct source
inspection, both the pinned and the latest release). `@SyscribeImplementedBy { path = '...'; }`
inside an `interface def { }` is a hard parse error, not silently dropped. For exactly these three
element kinds, the same fixed field set is instead reachable through a **structured directive line
inside the element's own `doc /* ... */` comment** (`REQ-TRS-SYSMLV2-014`):

```sysml
interface def IPowerInterface {
    doc /*
    Real documentation prose stays here.
    @SyscribeShortName: power-if
    @SyscribeImplementedBy: aidl/interfaces/car/power/IPowerInterface.aidl
    */
}
```

| Directive | Field(s) lifted |
|---|---|
| `@SyscribeShortName: <value>` | `shortName:` |
| `@SyscribeImplementedBy: <path>` | `implementedBy:` (drives `W023` exactly like the real annotation form) |
| `@SyscribeDomain: <value>` | `domain:` |
| `@SyscribeIntegrity: <key>=<value>[, <key>=<value>...]` (keys `asil`/`sil`/`pl`) | `asilLevel:`/`silLevel:`/`plLevel:` |

A recognized directive line is stripped out of the text that lands in the element's `doc:` field —
it's metadata, not documentation prose, exactly as a real annotation never appears in a `part
def`/`part`'s lifted `doc:` either. An unrecognized `@Something: ...` line is left in the doc text
untouched. A later directive for the same field overrides an earlier one, matching the real
annotation form's own last-wins behavior for repeated `@Syscribe*` annotations.

This is a **deliberately different spelling**, not an alternative parse of the same syntax — a
`.sysml` author writing metadata on these three element kinds uses a colon-suffixed comment line
specifically because the real `@Name{...}` form has nowhere to parse to here. Scoped to `interface
def`/`port def`/`connection def` only (not their usage counterparts) — see `examples/sysmlv2-submodel/`
and `ADR-SYS-SYSMLV2-001`'s addendum for the full design rationale, including why forking/vendoring
the parser to add real support was considered and rejected.

## 4. Validation

| Code | Condition |
|---|---|
| `W540` | A `_index.md` found anywhere inside a `sysmlSubmodel: true` package's subtree, other than that package's own anchor `_index.md` |
| `W541` | Either a `.sysml`/`.kerml` file failed to read (e.g. invalid UTF-8), or `sysml-v2-parser` failed to parse its contents |
| `W542` | Raised when an `allocation` usage's `allocate` endpoint chain is truncated (§20). `connect` endpoints no longer raise it: a dotted endpoint (`eng.pwr`) keeps its full `::` path (`Owner::eng::pwr`, GH #206), and an unresolvable tail is `W056`/`E127` |
| `W543` | Advisory: a `.sysml`/`.kerml` file in a `sysmlSubmodel:` subtree contains parsed constructs with no Syscribe mapping (`actor`, package-level `filter`, a KerML declaration, a `metadata` application whose `about` target does not resolve, a package declared with a qualified name, a `@SyscribeFeature` annotation that becomes no `appliesWhen:` (`@SyscribeFeature with no effect`, REQ-TRS-SYSMLV2-118), an `other package member` such as a package-level `connect`/`ref`/`succession`, an unresolved package-level `satisfy`/`include`, …; the full list with reasons is §6); raised once per file with per-kind counts, and the constructs are not ingested (REQ-TRS-SYSMLV2-030/-097/-098/-100). Example: `actor x2, filter x1`. It does not cover members nested inside a mapped definition's body (e.g. a requirement's `frame`/constraint body); gate it with `--deny W543` |
| `W544` | Advisory: an ingested usage's multiplicity has integer bounds with lower greater than upper, a negative bound, or a non-integer numeric literal bound (REQ-TRS-SYSMLV2-066); name or expression bounds are not evaluated |

All of them share a **dedicated code range**, distinct from the [stdio-subprocess plugin
family](stdio-plugins.md) (`E550`/`E551`/`W550`–`W553`) — this is native, always-on ingestion of a
trusted, compile-time dependency, not plugin execution, and conflating the two ranges would
misattribute the failure mode to anyone grepping a validation report.

A `W541` (either kind) downgrades only the affected file's contribution — fewer or no elements
from it — while every other file in the subtree, and the rest of the model, validates normally.
Never a hidden fallback to a previous run's output: a failed parse means fewer elements this run,
full stop.

## 5. Worked example

See [`examples/sysmlv2-submodel/`](https://github.com/sjames/syscribe/tree/main/examples/sysmlv2-submodel)
for a complete, runnable example: a small drone-propulsion model exercising every capability above
in one coherent scenario — multi-file merge, every mapped element kind, both `satisfy` forms plus
`verify`, a `TestCase` verifying a SysMLv2 element, a `variation`/`variant` pair gated by
`@SyscribeFeature` with two `Configuration`s making `--config`/`feature-check --deep` show real,
differing projection, and an unmapped-construct file demonstrating parse-broad/map-narrow.

```bash
syscribe -m examples/sysmlv2-submodel/model
syscribe -m examples/sysmlv2-submodel/model feature-check --deep
syscribe -m examples/sysmlv2-submodel/model validate --config CONF-QUAD-DRONE-001
```

Its own `README.md` documents every expected warning and a few real, general (not SysMLv2-specific)
gaps a realistic example surfaced along the way — worth reading if something in a real project's
own SysMLv2 submodel looks unexpectedly noisy.

## 6. What's not built yet

What is **not** mapped, and why. `W543` counts **package-level** members — a file's root being
the anchor package's own body (§31) — per kind, under the kind name shown. Members *inside* a mapped
definition's body that are outside the mapped set are skipped **and not counted** (last rows); the
list below is exact as of `REQ-TRS-SYSMLV2-100`, checked line by line against the 0.57 AST and
`ingest.rs`; §35 lists what changed with `sysml-v2-parser` 0.62 (several body members that 0.57
rejected are now read, and the rest of them are counted), and §37 what GH #577 mapped or counted
since.

| Construct (`W543` kind) | Why there is no mapping |
|---|---|
| `actor` (package level) | No actor element type exists, and the 0.57 AST keeps only the identification (`ActorDecl`), so there is no typing or body to carry. Actors inside `use case`/`case` bodies are mapped (`actors:`). |
| package-level `filter <expr>;` (`filter`) | No native target: `filter:` exists only on `View`/`expose`, and a package-level filter scopes imports, which the model does not carry. |
| KerML declarations (`classifier`, `feature`, `type`, `struct`, `inv`, `connector`, a bare relationship, ...) (`KerML declaration`) | KerML is the semantic layer below SysML structure; mapping a KerML `feature` to a SysML usage would assert semantics the source did not state. |
| a `metadata` application whose `about` target does not resolve (`metadata`) | Nothing in the submodel to attach it to. The application is still kept on its holder with `about:` set to the written target (§30), so the content is not lost; the count flags the dangling target. |
| a `package`/`library package`/`namespace` declared with a qualified name (`package A::B { ... }`) (`qualified package`) | The parser accepts the form, but the language gives it no meaning (a declaration takes a simple name), so reading it as `A` nested in `B` — or the reverse — would invent a declaration the author never wrote. Counted once per declaration; its members are not ingested (`REQ-TRS-SYSMLV2-100`). An anonymous `package { }` is a parse error, so it cannot occur; an anonymous `alias for X;` parses since 0.62 and is counted as `alias`. |
| a package-level `ref`, `connect`, `binding`, `succession`, `exhibit`, `include`, `expose`, `perform`, `assert constraint`, a user-defined-keyword declaration (`#kw def X`, `#kw x : X;`), and grammar the parser marks unsupported (`other package member`) | These are usage/relationship members of a *definition body* in the native format (`connections:`, `successionConnections:`, `performs:`, `exhibitsStates:`, `includes:`, `expose:` all live on an element); at package level there is no element to own them. Of these, only `connect`/`succession` (part bodies), `perform` (action bodies), `include` (use-case bodies) and `expose` (view bodies) are read inside a body — see the body row below for the rest. |
| a `textual representation` (`rep`) (`textual representation`) | No native field for an opaque representation in another language. |
| an unresolved package-level `satisfy`/`include` (`satisfy`, `include`) | No resolvable subject/target (§24, §25). |
| a `#T` prefix on a member that itself maps to nothing (`#T actor A;`) — *not counted* | The prefix is consumed by the member it precedes; the member is counted (as `actor`), the tag is not. A prefix on a usage that *does* map lifts onto it wherever it is declared (§32). |
| members inside a part/port/interface/action body outside the mapped set (GH #203, #555..#557) | Counted per kind in the file's `W543`: an `alias`, a `ref` usage, a keyword-less usage with neither a name nor a redefinition (`reference usage`), `allocate`, `constraint def`/`calc def`/`metadata def`/`use case def`, an anonymous `assert constraint` or one naming an existing constraint, a `require` constraint, a directed `action` parameter (`in action b { }`, `directed parameter`), a KerML declaration, an `exhibit state` body, an interface-usage `end`/`perform` member, a flow with no endpoints in an action, an `interface def` or an `interface` usage, named or anonymous (`flow`, once per flow; GH #568, #569), a `connect`/`bind`/`perform` whose shape cannot be mapped, and a lone `end` of an `interface def` (a connection needs two, `E125`; the other may be inherited). A nested `package` is the element's child package since GH #577. The members of state, case, constraint, occurrence, flow, allocation, connection and view bodies are mapped or counted (§37). Since GH #581 the members of requirement, calc and action bodies are mapped or counted too (§39); none is skipped without a count. |
| reference/cross subsetting on a step, loop-node, `perform`, guarded-succession, anonymous usage, subject, `end` or literal declaration (`reference subsetting`, `cross subsetting`) | The declaration becomes an entry (`subActions:`, `ends:`, `values:`, …) or nothing, and an entry has no `references:`/`crosses:` slot. On a usage that becomes an element the clause maps (§38). |
| the end-feature names of `allocate logical ::> a to physical ::> b` (`allocation end name`), the ends of an n-ary `allocate (a, b, c)` (`n-ary allocation end`) | `allocatedFrom:`/`allocatedTo:` hold the allocated elements only, one source and one target; there is no field for an end's own name or a third end. Needs a format decision (§37). |
| **Full SysML v2 static semantic validation** | Type-checking, multiplicity legality and standard-library-aware inheritance are a standards-compliant tool's job (e.g. `spec42`), not this AST-only ingestion; cross-boundary references resolve through Syscribe's own resolver. |
| `extend` of use cases | SysML v2 has no `extend`; an `include X;` whose name resolves to an ingested use case maps to `includes:` (§25). |

Two-way authoring is intentionally absent: the SysML v2 subtree stays authoritative and Syscribe only
reads it. `export-sysml` (§23) is the one-way writer for native elements, and it only writes
what it can read back identically.

## 7. `doc /* ... */` comment lift

A `part def`/`part`/`interface def`/`interface` (usage)/`port def`/`port`/`connection def`/
`attribute def`/`attribute`/`item def`/`item` may declare one or more `doc /* ... */` members.
The text lifts into the synthesized element's `doc` body — the same field a hand-authored `.md`
file's body below its `---` closer populates (`REQ-TRS-SYSMLV2-009`):

```sysml
part def RotorAssembly {
    doc /* The primary rotor/motor/battery propulsion chain. */

    port fuelSupplyPort : FuelPort;
}
```

`W600`/`W601`-style empty-doc-body warnings apply unchanged: this `RotorAssembly` clears `W600`
exactly as a hand-authored `PartDef` with the same body text would. A `part def`/etc. with no
`doc` member is unaffected — `doc: ""`, `W600` still fires, no regression.

**Multiple `doc` blocks concatenate**, in source order, joined by a blank line — the grammar
permits several, and there's no reason to silently drop any of them:

```sysml
part def CarSafetyServices {
    doc /* First paragraph. */
    doc /* Second paragraph. */
}
```

lifts to `doc: "First paragraph.\n\nSecond paragraph."`. Each block's own text is trimmed of the
incidental whitespace directly adjacent to `/*`/`*/` (delimiter padding, not content) before
joining, and a block that trims to nothing (`doc /* */`) is dropped rather than leaving a stray
blank line; internal formatting within a single block is left untouched — otherwise verbatim, no
Markdown rendering or reflow.

`variant part`/`variant attribute`/`variant port`/`variant item` usages, a plain `item` usage, and
a plain `interface` usage all lift their own `doc` block the same way their def counterparts do:
`ItemUsage.body` is an `AttributeBody`, the same shared shape `AttributeDef`/`AttributeUsage`/
`ItemDef` already use, and `InterfaceUsage`'s own `body_elements` carries its own
`InterfaceUsageBodyElement::Doc` variant, distinct from (but handled the same way as)
`InterfaceDef`'s `InterfaceDefBodyElement::Doc`.

A named `connection name : Type connect a to b { doc /* ... */ }` usage's own trailing body lifts
the same way (`REQ-TRS-SYSMLV2-012`) — reusing `connection def { }`'s own doc-reading logic
unchanged, since `ConnectionUsageMember.body` is the identical `ConnectionDefBody` shape:

```sysml
connection carDisplayToCompositor : DisplayLink connect carDisplayService to compositor {
    doc /* Over Interfaces::Display::ICompositorControl. */
}
```

lifts onto the synthesized `Connection` element, not the owning part — distinct from, and
independent of, `REQ-TRS-SYSMLV2-010`'s endpoint lift onto the *owning part's* `connections:`
field. A connection usage with no trailing body is unaffected.

## 8. Connection-endpoint lift

A `part def`/`part`'s named `connection name : Type connect a to b (, c)*;` usage member lifts its
endpoints onto the **owning** `part def`/`part`'s `connections:` field — the same field a
hand-authored `.md` file's `connections:` populates — so `connectivity` (and unscoped `n2`; see
the limitation disclosed below) show real, resolvable wiring for a `sysmlSubmodel: true` subtree
(`REQ-TRS-SYSMLV2-010`). Covers a `connection` nested inside a `variant part` usage too, lifting
onto that usage's own `connections:` the same way an ordinary `part`/`part def` does.

```sysml
part def Holder {
    part a : Ecu;
    part b : Ecu;

    connection c : SomeConnDef connect a.p1 to b.p1;
}
```

lifts a `connections: [{typedBy: SomeConnDef, from: <qname>::a, to: <qname>::b}]` entry onto
`Holder` — **not** onto the nested `c` element, which is still synthesized unchanged
(`REQ-TRS-SYSMLV2-007`'s existing mapping). The n-ary `connect (a, b, c)` form lifts to the same
`ends: [{binds: ...}, ...]` shape a hand-authored n-ary entry already uses.

**Endpoints are qualified to `<owning qname>::<head>`, not carried verbatim.** A literal
`{from: "a.p1", ...}` — what the `.sysml` source text itself says — never resolves to a graph
edge in this codebase (confirmed by investigation before implementing, not assumed): the
connection-edge resolver only matches an exact full qname or a `features:`-declared head, neither
of which a SysMLv2-synthesized part ever has. Only the chain's first segment is kept — `a.p1`
under `Holder` becomes `Holder::a`, dropping `.p1` — matching this same resolver's own existing
precedent for `features:`-declared endpoints exactly (head resolved, everything past it
discarded). See `ADR-SYS-SYSMLV2-001`'s addendum for the full two-round investigation. (§10 below
widens this one step further — a trailing segment isn't *always* discarded any more, only when
nothing local resolves it.)

A named connection usage with no `connect` clause (`connection c : SomeConnDef;`) contributes no
entry, unaffected. The anonymous binary-connector form (no `connection name :` prefix) stays
unmapped — no identity to synthesize an entry against, consistent with the module's existing
precedent for other anonymous forms.

**Remaining disclosed limitation:** `n2`'s own edge-collection reads only the first two ends of
any n-ary connection (native or SysMLv2-lifted alike), so a three-way `connect (a, b, c)` shows
`a`↔`b` but not `a`↔`c` in `n2`; `connectivity` correctly builds the full star. A pre-existing
`n2.rs` characteristic this requirement doesn't touch. (An earlier, now-resolved limitation —
scoped `n2 <qname>` reporting no parts at all for any SysMLv2 subtree — is fixed by
`REQ-TRS-SYSMLV2-011`, §9 below.)

## 9. `n2`'s scoped axis includes SysMLv2-synthesized children

`n2 <qname>`'s subpart axis previously came exclusively from the scope element's own `features:`
list — the native-Markdown convention for declaring inline-typed subparts. A SysMLv2 element's
subparts are separate, qname-nested elements instead (§2's containment mapping), never
`features:` entries, so scoped `n2` on any SysMLv2 subtree reported `(no parts in scope)`
regardless of how much real `connection` wiring it contained (`REQ-TRS-SYSMLV2-011`):

```
$ ./target/debug/syscribe -m examples/sysmlv2-submodel/model n2 \
    PropulsionSubsystem::Propulsion::Drone
N² Interface Matrix — PropulsionSubsystem::Propulsion::Drone (depth 1)

               rotorConfig
rotorConfig    ■
```

`n2`'s axis-selection now additionally includes every direct-child `PartDef`/`Part` by qname
containment, alongside the existing `features:` source (the two are additive and de-duplicated).
`powerPort` still doesn't appear — `n2`'s axis stays `PartDef`/`Part`-only, unchanged; a `Port`
was never in scope for it. A `REQ-TRS-SYSMLV2-010`-lifted connection between two qname-contained
parts now populates the off-diagonal cell the same way a `features:`-declared one always did.
Unscoped `n2` (already `Part`/`PartDef`-inclusive regardless of origin) and a `features:`-only
hand-authored model are both unaffected — this is a strict widening, not a SysMLv2-only special
case (a hand-authored model that happens to nest a `PartDef`/`Part` as a real child file, rather
than an inline `features:` entry, gains the same axis inclusion).

## 10. Resolving a dotted `connect` endpoint to a redeclared nested feature

§8's head-only qualification is the reliable default, but it's needlessly lossy when a `.sysml`
author explicitly redeclares the referenced feature on the usage itself, rather than only
inheriting it from the type (`REQ-TRS-SYSMLV2-013`):

```sysml
part def Top {
    part a : A {
        interface fooProvider : IFoo;
    }
    part b : B {
        interface fooClient : IFoo;
    }

    connection link1 : Link connect a.fooProvider to b.fooClient;
}
```

lifts the full-precision edge `Top::a::fooProvider -> Top::b::fooClient` — not just
`Top::a -> Top::b` — because `a`'s own body genuinely redeclares `fooProvider`, and `b`'s own body
genuinely redeclares `fooClient`. This resolution is purely **local**: for a two-segment chain
(`head.tail`, no further `.`), the owning body is searched for a `part` usage named by the head,
and *that* usage's own already-parsed body is searched for a direct
`port`/`attribute`/`interface`/nested-`part` child named by the tail — no resolver, no global
element list, no inheritance reasoning of any kind. Whenever that lookahead doesn't find a match
(the overwhelmingly common case — an inherited-only feature, a chain of three or more segments, or
a head that isn't itself a `part` usage in the same body), the endpoint falls back to §8's
existing head-only qualification exactly as before — a strict widening, never a new failure mode.

## 11. `W542` — a truncated `connect` endpoint (superseded by GH #206: full path kept, resolved by `W056`/`E127`)

§10's redeclaration lookahead only reaches a feature *explicitly redeclared* on the usage — the
far more common case (a feature *inherited* from the head's type, e.g. `part carDisplayService :
Services::CarDisplayService;` where `CarDisplayService` declares the interface, never redeclared
on the usage) still falls back to §8's head-only qualification, exactly as before. As of
`REQ-TRS-SYSMLV2-015`, that fallback is no longer silent: whenever a genuinely two-segment chain
(`head.tail`, no further `.`) can't be resolved via §10's lookahead, a `W542` finding identifies
the dropped segment:

```
$ ./target/debug/syscribe -m <model> validate
| W542 | .../Model.sysml | connect endpoint 'a.p1' has no locally-redeclared 'p1' feature on 'a'
                            -- truncated to the head-only edge 'Top::a' (a feature inherited from
                            'a's type, rather than redeclared on the usage, cannot be verified
                            without a full-model resolver; see REQ-TRS-SYSMLV2-013/-015) |
```

A chain that resolves via §10's lookahead, a bare (undotted) endpoint, and a three-or-more-segment
chain all raise no `W542` — the three-plus-segment case is §10's own separate, deliberate,
still-unwarned fallback (extending the lookahead to walk multiple levels was rejected as
unnecessary complexity), not something this requirement revisits. Full resolution through the
inherited type (rather than only warning) was considered and rejected: it needs the head's type's
full definition, which may live in a different file and isn't available as a synthesized element
yet at the single-file, ingest-time point this resolution runs at — the same reason §10's own
lookahead stayed purely local rather than reaching for a resolver.

## 12. Scoped resolution for `typedBy:` — `W600`'s documentation fallback across packages

The general validator's `W600` ("PartDef/Part has an empty documentation body") suppression — a
`Part` usage whose `typedBy:` target itself carries documentation doesn't also need its own —
originally only resolved a `typedBy:` reference by an exact, already-fully-qualified qname match.
A SysMLv2-authored `part x : Services::Documented;` written inside `package System { ... }`
produces the literal, *package-relative* text `"Services::Documented"` on `x`'s `typedBy:` — not
`Documented`'s real full qname (`SysML2::Services::Documented`) — since `ingest.rs` performs no
resolution of its own at parse time. The exact-match lookup only happened to succeed when a
`.sysml` file's content stayed in a single package; the moment SysMLv2 content spans more than one
package (the ordinary shape of a real, multi-file architecture submodel), the suppression stopped
firing where it should (`REQ-TRS-SYSMLV2-016`).

`Resolver::resolve_scoped_ref` now searches outward through the referencing element's own
enclosing-package scope chain — innermost first, down to the model root — before falling back to
the original exact/id/display-name lookup, so `Services::Documented` written inside `System`
resolves to `SysML2::Services::Documented` correctly. Originally scoped narrowly to `W600`'s
suppression check; `graph.rs`'s `TypedBy` edge and `W007`'s "never used as a supertype or type"
tracking were widened the same way next (`REQ-TRS-SYSMLV2-017`, below). The `mutate::guard`
dangling-`typedBy:` check (`EREF`) remains on the plain, unscoped lookup — see
`ADR-SYS-SYSMLV2-001`'s addenda for why each call site was widened (or deliberately deferred) on
its own.

## 13. Widening scoped resolution to `W007` and `graph.rs`'s `TypedBy` edge

A real, multi-file `.sysml` submodel — where splitting interfaces, services, and system
composition into separate packages is the normal, encouraged shape — hit the same root cause as
§12 in two more places: `W007` ("defined but never used as a supertype or type") flagged a `*Def`
as unused whenever its only reference was a cross-package, package-relative `typedBy:`/`supertype:`
(confirmed against a real CarOS/`sabaton-caros` conversion: 35 of 36 `W007` warnings there were
this exact false positive), and `graph.rs`'s `TypedBy` edge — which did a bare exact-qname
`idx.get` lookup, narrower even than plain `resolve_ref` — silently produced no edge at all for the
same reference, so `connectivity`/`n2`/`impact` never traversed it.

`REQ-TRS-SYSMLV2-017` routes both through `resolve_scoped_ref`, the same widening §12 already made
for `W600`. `exhibitsStates:` is deliberately left on the plain `resolve_ref` — it is never
synthesized by SysMLv2 ingestion, so it is always already fully qualified from the model root. The
`Supertype` graph edge and the `mutate::guard` dangling-`typedBy:` check (`EREF`, gating MCP
guarded-write commits) are not widened by this requirement — a write-path guard rail deserves its
own scrutiny, separate from a read-path validator warning or graph traversal.

## 14. State machines and actions — `REQ-TRS-SYSMLV2-018`/`-019`

`state def`/`state` and `action def`/`action` join the fixed mapped set, becoming real `StateDef`/
`State`/`ActionDef`/`Action` elements — see [State Machines](state-machines.md) for the full native
target schema this mapping produces. A top-level `state`/`action` usage (declared directly in a
package or part) becomes its own real, qname-addressable element; a `state`/action-body construct
found *nested inside* another `StateDef`/`ActionDef`'s own body becomes inline YAML data only
(`subStates:`/`subActions:`/`controlNodes:`), never a separate element — matching how a
hand-authored composite state machine or activity is already written.

```sysml
state def FlightStates {
    state disarmed {
        transition first disarmed accept StartCmd then armed;
    }
    state armed;
    then disarmed;
}
action def MissionExecution {
    action takeoff;
    action navigate;
    first takeoff then navigate;
}
```

synthesizes `subStates:`/`transitions:` and `subActions:`/`successionConnections:` in exactly the
shape a hand-authored `FlightStates.md`/`MissionExecution.md` would use — the existing `W070`–`W080`
completeness checks apply identically, with no validator changes at all.

**A real, non-negotiable ceiling**: `fork`/`join`/`decide`/`merge` block bodies are parsed by
`sysml-v2-parser` and then discarded by the parser itself — their `{...}` contents carry no data to
recover, at any pinned version. They become flat `controlNodes:` markers (`{name, kind}` only, no
internal content) — not a Syscribe scope choice, an upstream parser fact. Guard/condition text for
the long tail of `Expression` shapes this crate doesn't specially recognize (`Classification`/
`Select`/`Collect`/`Conditional`/…) falls back to a fixed placeholder rather than vanishing — a
Syscribe-owned, revisitable-later limitation, explicitly distinct from the fork/join ceiling above.
See `ADR-SYS-SYSMLV2-001`'s addendum for the full rationale.

## 15. Views, viewpoints, and renderings — `REQ-TRS-SYSMLV2-020`/`-021`/`-022`

`view def`/`view`, `viewpoint def`/`viewpoint`, and `rendering def`/`rendering` join the fixed
mapped set — see [`model/Viewpoints/SystemsEngineerViewpoint.md`](https://github.com/sjames/syscribe/blob/main/model/Viewpoints/SystemsEngineerViewpoint.md)
and [`model/Views/SystemArchitectureView.md`](https://github.com/sjames/syscribe/blob/main/model/Views/SystemArchitectureView.md) for the
native target schema this mapping produces. Every one of the six kinds, wherever declared, becomes
its own real, qname-addressable element — unlike state machines/activities, there's no "nested vs.
top-level" split, since none of these six carry a further, separate `RawElement` inside their own
body.

```sysml
package Views {
    viewpoint def SafetyViewpoint {
        stakeholder SafetyEngineer;
        purpose SafetyCoverage;
    }
    rendering def TableRendering;
    view def SystemView {
        render asTable : TableRendering;
    }
    view archView : SystemView {
        expose UAV::Airframe;
        expose UAV::Propulsion::*;
        satisfy SafetyViewpoint;
    }
}
```

synthesizes a `ViewpointDef` with `stakeholders:`/`concerns:`, a `RenderingDef`, a `ViewDef` with
`rendering:`, and a `View` with `expose:`/`viewpoint:`/`rendering:` — exactly the shape a
hand-authored `SystemArchitectureView.md` uses. `expose:` entries are always flat qname strings
(never a `{ref, isRecursive, filter}` map), matching real hand-authored usage; the existing `W500`/
`W502` cross-reference checks apply identically, with no validator changes at all.

**Structural asymmetries, not oversights**: a `view def`'s own body cannot syntactically carry
`expose`/`satisfy` at all — only a `view` usage can (see `ADR-SYS-SYSMLV2-001`'s addendum for why
this lines up with `W500`/`W502`'s existing scope rather than fighting it). There is no dedicated
`Viewpoint` usage element kind; a `viewpoint <name> defined by <Type>;` usage synthesizes a `View`,
matching the native schema's own framing of `View` as "usage of a ViewDef or ViewpointDef".
`ViewpointDef`'s `methods:`/`satisfiedBy:` fields are never populated by this mapping — deliberately,
per §12.1's OSLC upstream-link-direction rule, not because the information is unavailable. A
`view`/`viewpoint`/`rendering` declared directly inside a `part` usage body failed to parse on 0.54
(a `W541`) and was invisible on 0.55; since the 0.57 grammar reaches it (`REQ-TRS-SYSMLV2-080`), it is
its own native element, qualified under the part usage (§29).

## 16. Concerns — `REQ-TRS-SYSMLV2-023`

`concern def`/`concern` joins the fixed mapped set — the direct follow-on to §15's Viewpoint work:
`ViewpointDef.concerns:`/`RequirementDef.concerns:` are native fields, but until this mapping
nothing existed for them to reference. `ElementType::ConcernDef`/`ElementType::Concern` already
existed in the native schema; this mapping is what finally makes them reachable.

```sysml
package Concerns {
    concern def BaseConcern;
    concern def MassConcern : BaseConcern {
        subject vehicle : UAV::UAVSystem;
        stakeholder ChiefEngineer;
    }
    concern massBudgetConcern : MassConcern;
}
```

synthesizes a `ConcernDef` (`MassConcern`, `supertype: BaseConcern`, `subject: UAV::UAVSystem`,
`stakeholders: [ChiefEngineer]`) and a `Concern` (`massBudgetConcern`, `typedBy: MassConcern`) —
the existing hand-authored `ConcernDef`/`Concern` schema, just never previously exercised anywhere
in `model/`.

**A structural quirk worth knowing**: the vendored parser has no separate `ConcernDef` AST struct —
one `ConcernUsage` node parses both `concern def X` and `concern x` forms, `is_definition`
discriminating them, and the *same* `: Y` clause means a supertype for the definition form but a
typedBy for the usage form (see `ADR-SYS-SYSMLV2-001`'s addendum for the full parser-level
rationale). A `concern`/`concern def` declared inside *any* `part`/`part def` body — not just a
`part` usage body, unlike View/Viewpoint/Rendering — fails to parse outright, degrading to `W541`
(§4). `requires:`/`assume:`/`parameters:` are not lifted by this mapping (no expression-rendering
work has been built for `RequireConstraint`'s nested content yet, for any element kind); and no new
validator check resolves `concerns:` entries against real `ConcernDef`s — both existing
hand-authored Viewpoint files write `concerns:` as free prose today, not qnames, so adding one now
would immediately fire on correct, already-committed content.

## 17. Flows — `REQ-TRS-SYSMLV2-024`

`flow def`/`flow` joins the fixed mapped set — cross-referencing
`model/Flows/PowerFlowDef.md`/`TelemetryFlowDef.md` as the target hand-authored shape.

```sysml
package Flows {
    flow def PowerFlow;
    part def Battery { port out; }
    part def Motor { port in; }
    part def Drone {
        part battery : Battery;
        part motor : Motor;
        flow battery.out to motor.in;
        message alertEvt : Fault from battery to motor;
    }
}
```

synthesizes a `FlowDef` (`PowerFlow`) and, on the owning `Drone` part, a `flowConnections:` list
with two entries — one from the anonymous `flow battery.out to motor.in;` (`kind: streaming`, no
`name:`) and one from the named `message alertEvt : Fault from battery to motor;` (`kind: message`,
`name: alertEvt`, `item: Fault`) — matching §8.6.2's `flowConnections:` sub-schema exactly. Because
the named one has a name, it *also* becomes its own standalone `Flow` element
(`Drone::alertEvt`, `itemType: Fault`) — the same dual element-plus-lift pattern §8's `connections:`
lift already established for named `connection` usages nested in a part.

**A parser-grammar quirk worth knowing, found only by testing against real parsed output**: a
`flow`/`message` endpoint like `battery.out` parses as `Expression::MemberAccess`, not
`Expression::FeatureChainRef` — a different shape than a plain `connect` endpoint's identical-looking
`a.p1` syntax uses (see `ADR-SYS-SYSMLV2-001`'s addendum). `ends:`/`itemType:` (§8.6.1's `FlowDef`
fields, matching `model/Flows/PowerFlowDef.md`'s own shape) are **not** derived from a `flow def`'s
own body — the vendored parser gives no unambiguous "this nested member is an end port" signal to
extract them from. `payload.multiplicity` (`of qty : Payload[1..3]`) is not lifted either (no
multiplicity-to-string renderer exists yet). A `flow` nested inside an `action def`, an `action` or
an `interface def` body lifts onto that element's own `flowConnections:` since GH #557 (§34).

## 18. Enumerations — `REQ-TRS-SYSMLV2-025`

`enum def`/`enum` joins the fixed mapped set — cross-referencing
`model/Enumerations/ArmStatus.md`/`FlightMode.md` as the target hand-authored shape. The simplest
mapping in this series: no cross-element lift like Flow, no struct-folding like Concern.

```sysml
package Enums {
    enum def ArmStatus {
        enum disarmed;
        armed;
        fault;
    }
    part def Vehicle {
        enum armStatus : ArmStatus;
    }
}
```

synthesizes an `EnumerationDef` (`ArmStatus`, `values: [{name: disarmed}, {name: armed}, {name:
fault}]` — the `enum` keyword prefix is optional per the grammar, both forms shown above) and, nested
inside `Vehicle`, an `Enumeration` (`armStatus`, `typedBy: ArmStatus`) — the existing hand-authored
`EnumerationDef`/`Enumeration` schema, just never previously exercised by SysMLv2 ingestion.

Since GH #602 (`REQ-TRS-SYSMLV2-116`, §42) an `enum def`'s doc and `@T { … }` applications are its
doc and `metadata:`, and each literal carries `value:`/`unit:`/`valueKind:` for an initializer
(`low = 0.25 [SI::m];`) and `metadata:` for its `#T` prefixes and body applications. An `Enumeration`
(the usage) keeps its `multiplicity:` and value.

## 19. Cases, analysis cases, verification cases — `REQ-TRS-SYSMLV2-026`/`-027`/`-028`

`case def`/`case`, `analysis def`/`analysis`, and `verification def`/`verification` join the fixed
mapped set — the "case family" — deliberately **excluding** `use case def`/`use case`, which stays
unmapped (see §2's example above).

```sysml
package Cases {
    part def System;
    part def Pilot;
    attribute def VerdictKind;
    verification def SafetyVerification {
        doc /* Confirms the safety case holds. */
        subject sys : System;
        actor pilot : Pilot;
        objective safetyObjective : VerdictKind;
        return verdict : VerdictKind;
    }
    analysis def PerformanceAnalysis {
        subject sys : System;
        return thrust : System;
    }
}
```

synthesizes a `VerificationCaseDef` (`subject: System`, `actors: [Pilot]`, `objectives:
[safetyObjective]`, `result: VerdictKind`, doc lifted) and an `AnalysisCaseDef` — the existing
hand-authored `CaseDef`/`AnalysisCaseDef`/`VerificationCaseDef` schema (§8.12), never previously
exercised by SysMLv2 ingestion and, unlike most kinds in this series, never exercised by a
hand-authored `model/` example either — this mapping follows the spec text and the AST directly.

**All six constructs (`Case`/`AnalysisCase`/`VerificationCase`, each Def and Usage) share exactly
one AST body type** — a real, structural confirmation of SysMLv2's own specialization hierarchy
(`AnalysisCase`/`VerificationCase` specialize `Case`), not a coincidental resemblance. **A real
reachability asymmetry worth knowing**: only `analysis def`/`analysis` can be declared directly
inside a `part` *usage* body — `case`/`verification` fail to parse there outright, degrading to
`W541` (§4), the same posture Concern's Package-only gap established. `verifies:`/
`verdictExpression:`/`verdictType:` (§8.12.3's `VerificationCaseDef`-specific fields) are **not**
lifted — the grammar this pinned parser version implements for case bodies carries no verify-statement
or verdict-semantics content at all, confirmed against the vendored crate's own compliance-matrix
caveat marking this family's body-depth coverage `partial`.

## 20. Allocation definitions — `REQ-TRS-SYSMLV2-029`

`allocation def` joins the fixed mapped set as a native **`AllocationDef`** — the existing
`ElementType` for SysMLv2's `allocation def` (the native schema already carried it; ingestion
simply never produced one). It is mapped both at package level and nested in a `part def` body
(a `part` *usage* body has no allocation variant at all in this parser version):

```sysml
package Deploy {
    allocation def SoftwareToHardware {
        doc /* Deploys a software component onto a hardware board. */
    }
    part def Rack {
        allocation def RackSlot;
    }
    allocation deployCtl : SoftwareToHardware;   // typedBy: SoftwareToHardware -> resolves
    allocation slotUse : Rack::RackSlot;          // typedBy: Rack::RackSlot -> resolves
    allocation broken : NoSuchAllocationDef;      // E111
}
```

synthesizes `Deploy::SoftwareToHardware` and `Deploy::Rack::RackSlot` as `AllocationDef`s
(`supertype:` from a `:>` clause, `doc` lifted by the same helper `flow def` uses — the two share
one thin `DefinitionBody` AST type). Because the definition now exists in-model, an ingested
`allocation` usage's `typedBy:` is checked like every other `typedBy:` (`E111`, §4 of the
[validation rules](../validation/rules.md)) — previously every ingested `Allocation` was exempted
from `E111`, which also hid genuinely dangling types (GH #142). A usage typed by a standard-library
name (`Allocations::Allocation`, bare `Allocation`) is a library reference and is never flagged.

### The `allocate` clause becomes an allocation edge (GH #144)

A named allocation usage's `allocate <source> to <target>` clause is lifted onto the synthesized
`Allocation` as `allocatedFrom: [<source>]` / `allocatedTo: [<target>]` — a §12.9 **form 2**
allocation — so an ingested allocation feeds the unified allocation-edge set exactly like a
Markdown `Allocation` element: `E314` (deployment allocation), `W034` (freedom from
interference), `W503` (redundancy), `matrix --allocations` and the derived `allocatedFrom` index.

```sysml
package Deploy {
    part def Controller { part ctl : CtlSw; }
    part def Hw { part mcu : Mcu; }
    part sys : Controller;
    part board : Hw;

    allocation deploy : SoftwareToHardware allocate Arch::SwPackage to Arch::Board;
    allocation chained allocate sys.ctl to board.mcu;
    allocation truncated allocate sys.nosuch to board;   // W542, edge sys -> board
    allocation dangling allocate NoSuchSource to NoSuchTarget;   // E502 / E503
}
```

Unlike `connect` lifting (§8/§10, a purely local AST lookahead), allocation endpoints are
resolved **after** the whole model is merged, because they routinely cross packages and name
features a usage inherits from its type:

| Endpoint | Resolution |
|---|---|
| `Arch::SwPackage` | Head resolved innermost scope first — `Deploy::Arch::SwPackage`, then each enclosing namespace, then the model root — so a native Markdown element resolves too |
| `sys.ctl` | Head `sys` → `Deploy::sys`; `ctl` is not declared on the usage, so it is looked up through `sys`'s `typedBy:`/`supertype:` chain → `Deploy::Controller::ctl` |
| `sys.nosuch` | No such feature anywhere on the chain: truncated to the deepest resolved prefix (`Deploy::sys`) with a `W542` naming the endpoint |
| `NoSuchSource` | Resolves nowhere: kept as written (`.` → `::`), reported by `E502` (`allocatedFrom`) / `E503` (`allocatedTo`) |
| `'REQ-X-001'` | A stable id is global and kept verbatim |

The optional `end ::>` end-name prefix (`allocate logical ::> a to physical ::> b`) is accepted and
ignored. The **anonymous** `allocate a to b;` statement has no identity to synthesize an
`Allocation` element against and stays unmapped — give it a name (`allocation n allocate a to b;`)
or author the edge natively (`allocatedTo:` on the source).

---

## 21. Inspecting a submodel — `syscribe sysml` / MCP `sysml_submodels` (`REQ-TRS-SYSMLV2-031`/`-032`)

```bash
syscribe -m model/ sysml          # human-readable report
syscribe -m model/ sysml --json   # machine-readable
```

For each `sysmlSubmodel: true` package the report shows the files parsed (and whether each
parsed — a failure is also a `W541`), the ingested element counts per kind, the unmapped-construct
counts per kind (the data behind `W543`) and the `W540`-`W543` findings. It is read-only and exits
zero, also when the model has no submodel (the JSON then has an empty `submodels` array).

```json
{"submodels": [{"package": "model::PropulsionSubsystem", "fileCount": 3, "filesParsed": 3,
  "elementTotal": 26, "elementsByKind": {"PartDef": 3, "Port": 3},
  "unmappedTotal": 0, "unmapped": {}, "findings": []}]}
```

The read-only MCP tool `sysml_submodels` (no arguments) returns exactly the same JSON from the
server's in-memory model. The data comes from `syscribe_model::sysmlv2::report`.


## 22. Constraints, calcs, use cases and package docs — `REQ-TRS-SYSMLV2-033`..`-036`

`constraint def`/`constraint`, `calc def`/`calc`, `use case def`/`use case` and a package-level
`doc` are ingested into the existing native types, and `W543` no longer counts them.

```sysml
package Analysis {
    doc /* Mass and economy analysis. */          // -> the Analysis package's doc text
    constraint def MassLimit {
        in actualMass : Real;
        in maxMass : Real;
        actualMass <= maxMass                       // -> expression: "actualMass <= maxMass"
    }
    constraint massCheck : MassLimit;               // -> Constraint, typedBy: MassLimit
    calc def FuelEconomy {
        in distance : Real;
        in fuel : Real;
        return economy : Real;                      // -> returnType: Real
        distance / fuel                             // -> body: "distance / fuel", bodyLanguage: kerml
    }
    use case def Drive { subject v : Vehicle; actor d : Driver; }
}
```

| SysMLv2 | Native | Lifted fields |
|---|---|---|
| `constraint def` / `constraint` | `ConstraintDef` / `Constraint` | `supertype:` or `typedBy:`, `parameters:`, `expression:` (opaque string), doc |
| `calc def` / `calc` | `CalculationDef` / `Calculation` | `typedBy:`, `parameters:` (incl. `direction: return`), `returnType:`, `body:` + `bodyLanguage: kerml`, doc |
| `use case def` / `use case` | `UseCaseDef` / `UseCase` | `supertype:`/`typedBy:`, `subject:`, `actors:`, `objectives:`, `result:`, `isAbstract:`, doc |
| `doc /* ... */` in a package | the `Package` element | doc text |

Expression text is kept as an opaque string and never evaluated. Where the parser allows them:
package level (constraint/calc def, use case def/usage, constraint usage); a `calc`/`use case`/
`constraint` usage in a `part def` body; a `constraint` usage in a `part` usage body. A non-`draft`
ingested `UseCaseDef` raises the existing advisory `W307` (no `refines:`). Not lifted: nested
constraint members, `assert`/negation, `include`/`extend` (see §24).


## 23. Exporting native elements as SysML v2 text — `export-sysml` (`ADR-SYS-SYSMLV2-002`, `REQ-TRS-SYSMLV2-037`..`-042`)

Ingestion is read-only; **export** is a separate, one-way writer for handing a Syscribe model to
SysML v2 tooling:

```bash
syscribe -m model/ export-sysml                       # whole model to stdout
syscribe -m model/ export-sysml UAV --out uav.sysml   # one package subtree to a file
syscribe -m model/ export-sysml --out out/            # one .sysml per top-level package
```

| Syscribe | SysML v2 |
|---|---|
| directory / `Package` | nested `package` (missing levels become implicit packages) |
| `PartDef` / `Part` | `part def` / `part` (`supertype` -> `:>`, `typedBy` -> `:`, `multiplicity` -> `[n]`, `isAbstract` -> `abstract`) |
| `PortDef`/`Port`, `AttributeDef`/`Attribute`, `ConnectionDef`/`Connection`, `InterfaceDef`/`Interface`, `ItemDef`/`Item` | the matching `... def` / usage |
| `RequirementDef`, native `Requirement` | `requirement def` (native ones named by their stable id, e.g. `'REQ-X-001'`; body as `doc /* */`; `verifies:` -> `verify <target>;`) |
| `ActionDef`/`Action`, `StateDef`/`State` bodies | the statements ingestion reads back (§26, REQ-TRS-SYSMLV2-056..058); anything it would not read back identically is a `//` comment |
| `ConstraintDef`/`CalculationDef` and usages | header, doc, `in`/`out`/`return` parameters and the `expression:`/`body:` text (REQ-TRS-SYSMLV2-052) |
| `satisfies:` on a part | `satisfy <target>;` in its body |
| `satisfies:` on any other element | a package-level `satisfy <target> by <element>;` (REQ-TRS-SYSMLV2-051) |
| usage `subsets:` / `redefines:` | `:> a, b` / `:>> a` after the typing and multiplicity (REQ-TRS-SYSMLV2-049) |
| inline `features:` / `connections:` on a part | `attribute`/`port` members (a numeric `value:` with `unit:` becomes `= 5 [kg]`), `connection ... connect a.x to b.y;` |
| `EnumerationDef`/`Enumeration`, `LibraryPackage`/`Namespace`, `AllocationDef`/`Allocation`, `FlowDef`/`Flow`, `RenderingDef`/`Rendering`, `Case`/`CaseDef`, `ExhibitState`, `Individual` | `enum def` (`values:` as `enum a = v;` literals) / `enum`, `library package` / `package`, `allocation def` / `allocation n : T allocate a to b;` (an `Allocation`'s `features:` edge entries, `allocatedFrom` + `allocatedTo`, become `allocate a to b;` members), `flow def` / `flow`, `rendering def` / `rendering`, `case def` / `case`, `exhibit state`, `individual occurrence` |
| `UseCaseDef`/`UseCase`, `AnalysisCaseDef`/`AnalysisCase`, `VerificationCaseDef`/`VerificationCase`, `ViewDef`/`View`, `ViewpointDef`, `ConcernDef`/`Concern` | `use case def` / `analysis def` / `verification def` / `view def` / `viewpoint def` / `concern def` and their usages; `subject` -> `subject : T;`, `actors` -> `actor a : T;`, `objectives` -> `objective o;`, `includes` -> `include use case u;`, `verifies` (cases and requirements) -> `verify r;`, `stakeholders`/`concerns`/`framedConcerns` -> `stakeholder`/`frame concern`, a view's `viewpoint`/`rendering`/`expose` -> `satisfy`/`render`/`expose`, a requirement's `requires`/`assume` -> `require constraint`/`assume constraint`, its `parameters` -> `attribute` members |
| anything else (`TestCase`, `ADR`, `PlanningItem`, `FeatureDef`, `EventOccurrenceDef`, ...) | `// skipped: <qname> (<type>)` and a count in the summary |

**Fields written as valid SysML v2 (GitHub #204).** Beyond the kinds above, the writer emits these
frontmatter fields instead of dropping them: package `imports:` (`import A::*;`, `public import`) and
`aliases:`; `ends:` of `InterfaceDef`/`ConnectionDef`/`FlowDef` (`end a : ~T [m];`) and of a connection
usage (`connect (e1 ::> a, e2 ::> b, e3 ::> c)` for three or more); a port's `isConjugated` and a port def's
`conjugates` (usages typed by the conjugating def are written `: ~Original`); inline `redefines`/`subsets`;
`bindingConnections` (`bind a = b;`); `flowConnections` (`flow of T from a to b;`, `message`); `performs`
and `exhibitsStates`; `timeSlices`/`snapshots`; `dependsOn` (a package-level `dependency from X to Y;`);
`isOrdered`/`isNonunique`/`isReference`/`isDerived`/`isConstant`, `valueKind` (`=`, `:=`, `default =`,
`default :=`) and `isVariation` (`variation part`, never `abstract variation`, which the grammar rejects);
`isParallel` on states (`state def S parallel { }`); `parameters:` of an `ActionDef`/`Action`
(`in`/`out`/`inout`; `return` is written `out`, since an action def has no `return`); `isAsserted`/
`isNegated` on a constraint usage (`assert [not] constraint`); an interface's or connection's `constraints:`.
Connection and flow endpoints are feature chains relative to the owning element (`a.p`, never a quoted
`'a.p'`), and a `connections:` entry that ingestion also produced as a `Connection` child element is written
once, merged into the child's header. A string `value:` that parses as an expression
(`capacityWh * 0.5`, `Color::red`) is written as that expression; plain text, including a hyphenated token
such as `VIN-1234`, stays a string literal. An inline feature with no `type:` takes its usage keyword
(`part`, `port`, `item`, ...) from the definition its `typedBy` names, and is an `attribute` only when that
is unknown.

**Nothing is dropped silently.** A SysML-semantic field the writer cannot express (`readonly`, an
import `filter`, a `succession` flow, the `conjugates` of the def itself, a unit with no value, the
`expose` of a part, ...) becomes a `// dropped: <field> on <qname>` comment at the place it was found and is
counted: the summary reads `dropped N field(s) (<field> xK, ...)` and `ExportReport::dropped` /
`dropped_fields` carry the same data. Native process metadata with no SysML v2 counterpart (`status`,
`tags`, `derivedFrom`, safety and security attributes, ...) is out of scope and is not reported.

The export is lossy and deterministic; re-importing it into a `sysmlSubmodel: true` package
reproduces the supported kinds and qnames (a native `Requirement` returns as a `RequirementDef`),
which is exactly what the parse-back tests check. The MCP tool `export_sysml {package?}` returns
the same text without writing anything. The writer is `syscribe_model::sysmlv2::export`.

## 24. Closing ingestion gaps — `REQ-TRS-SYSMLV2-043`..`-048`

More of what the parser exposes now lands in a native target; each stops counting toward `W543`.

| SysML v2 | Native | Notes |
|---|---|---|
| `alias m for X;` in a named package | `aliases: [{name: m, for: X}]` on that `Package` | the field the scoped resolver already reads (spec 3.7.2); `<s>` short names become `shortName`; a **root-level** alias lifts onto the anchor package since `REQ-TRS-SYSMLV2-095` (§30) |
| `library package` / `namespace` | `Package` | at the file root or nested; same-named declarations merge; the `standard` flag is dropped |
| `metadata def N :> S` | `MetadataDef` | `supertype:`, `isAbstract:`, doc, and since §30 its `attribute` members as `features:`; metadata *applications* are mapped since `REQ-TRS-SYSMLV2-086` (§30) |
| `satisfy R by X;` at package level | `X`'s `satisfies:` gains `R` | `X` is resolved innermost-scope-first after the whole subtree is merged; an unresolved subject, the bare `satisfy R;` shorthand, a negated or inline one stay counted as `satisfy` |
| `doc /* */` in `requirement def` / `requirement` | the element's doc text | joined and trimmed like every other doc lift |
| `part`/`attribute`/`port`/`item` usage `[m]`, `:>`, `:>>` | `multiplicity:` (`2`, `0..1`, `1..*`, `*`), `subsets:`, `redefines:` | resolved by the `E112`/`E113` structural checks like `typedBy:` |

```sysml
package P {
    part def Axle;
    part def Car {
        part wheels : Axle [2];
        part spare  : Axle [0..1] :> wheels;      // multiplicity: "0..1", subsets: [wheels]
    }
    alias Wheelset for Car;                        // P gains aliases: [{name: Wheelset, for: Car}]
    satisfy 'REQ-X-001' by Car;                    // Car gains satisfies: ['REQ-X-001']
}
```

**Deliberately not mapped** (still `W543`): `extend` of use cases (SysML v2 has none) and an
`include` whose name does not resolve (see §25); see §6 for package-level `actor`,
`filter`, textual representation and the KerML declaration forms, which have no native target
(`occurrence`, `individual def` and named `dependency` were mapped later, §29; `metadata`
applications and anonymous `dependency` in §30). `item`
usages are limited by the parser to `item name [m] : T` (a trailing `T[m]` is not read), and a
package-level `item` usage is read without its typing. No new validation code was added: an
advisory for a usage typed by a non-definition was evaluated and skipped, since the native format
does not enforce that rule for hand-authored elements either. `syscribe sysml`/`sysml_submodels`
take their counts from the ingestion pass itself, so an unresolved package-level `satisfy` (or
`include`) appears in the report exactly as in `W543` (REQ-TRS-SYSMLV2-059).

## 25. `include`, attribute values/units, parser version — `REQ-TRS-SYSMLV2-053`..`-055`, `-059`

| SysML v2 | Native | Notes |
|---|---|---|
| `include Pay;` / `then include Pay;` in a `use case def`/`use case` body | `includes: [<qname of Pay>]` | `Pay` is resolved innermost-scope-first against the ingested `UseCaseDef`/`UseCase` elements; an unresolved name (or one naming a non-use-case, or the use case itself) is dropped and counted as `include` in `W543` |
| `attribute mass : Real = 12.5 [kg];` (in a `part def`/`part` body) | `Attribute` with `value: 12.5`, `unit: kg` | only *literal* values (number, string, boolean) map; any other expression leaves `value:` unset. `unit:` is a standard element field (the spec's inline-feature shorthand) |

`export-sysml` writes `unit:` back as `= 12.5 [kg]`. A package-level `attribute x : T = v;` is an attribute usage on the pinned parser, like any other.

`syscribe sysml` prints `Parser: sysml-v2-parser <version> (AST <n>)` and `--json`/MCP `sysml_submodels`
carry `parser: {name, version, astVersion}`. A test compares the reported version with the pin in
`crates/syscribe-model/Cargo.toml`, so it cannot go stale.

**Parser version.** `sysml-v2-parser` is pinned at 0.62.0 (`REQ-TRS-SYSMLV2-073`; the move from
0.57.0 is described in §35). On the earlier move to 0.57.0, behaviour stayed the same as on 0.54 apart from four documented, parser-driven differences, recorded in the
`ADR-SYS-SYSMLV2-001` migration addendum: a bare package-level `attribute`/`port`/`item` is read as
the usage it is (not a definition), constructs 0.54 rejected for the whole file (a `view` in a `part`
usage, `then fork`/`join`/`decide`) no longer raise `W541`, a placeholder guard that is not an
expression is exported as a comment with the reason "does not parse". The 0.57 parser also removes
three earlier limits (`REQ-TRS-SYSMLV2-074`..`-076`): a guarded succession `first a if g then b;` is
ingested into the native `guard:` of a `successionConnections:` entry and exported in that form; an
`include` target may be qualified or use the declaring form; and a bare package-level `attribute`
carries its `value:`/`unit:` (`attribute maxMass : Real = 12.5 [kg];`).

## 26. Exported behaviour bodies — `REQ-TRS-SYSMLV2-056`..`-058`

`export-sysml` writes `ActionDef`/`Action` and `StateDef`/`State` bodies in exactly the statement forms
ingestion (§§ on states/actions) reads, and only when it can prove the round trip: each top-level
entry is re-parsed through the real ingestion converters and emitted only if it comes back equal.

| Native | SysML v2 text |
|---|---|
| `subActions:` `PerformAction` | `action n [: T];` |
| `PerformAction` / `SendAction` with `operation:` (a call, §36) | `action n : Op { in arg = v; @SyscribeStep { operation = 'Op'; } }` / `send n : Op [to t] { in arg = v; @SyscribeStep { … } }` |
| `AcceptAction` / `SendAction` | `accept n [: payload];` / `send n [: payload];` |
| `AcceptAction` with `after:` (§36) | `action n accept after 2 [s] { @SyscribeStep { 'after' = '2 s'; } }`; beside a payload, the annotation alone |
| `AssignmentAction` | `assign target := value;` |
| `LoopAction` (`while`/`loop`/`for`; no `loopKind` is `while`, §36) | `while c { … }` / `loop { … }` / `for v in seq { … }` |
| `IfAction` (`then`/`else`) | `if c { … } else { … }` |
| `TerminateAction` | `terminate [target];` |
| `controlNodes:` | `fork n;` `join n;` `decide n;` `merge n;` |
| `successionConnections:` | `first a then b;` |
| `entryAction:`/`doAction:`/`exitAction:` | `entry action n;` `do action n;` `exit action n;`; a `{send, via, payload}` map is `entry send new T(k = e) via p;` (§41) |
| `subStates:` (+ `isInitial`/`isFinal`) | nested `state n [: T] { … }`, `then n;`, `final n;` |
| `transitions:` | `transition first s accept a [via p] if g do effect then t;` (nested: the `first s` clause is the stored `source`, omitted when absent); `as:`, `after:`/`when:`, a send `effect:`, `assign:` and `internal:` as in §41 |

**What becomes a comment** (`// subAction not exported (<reason>): <what>`): an unknown `kind:`/`loopKind`;
extra fields ingestion cannot hold (anything but the documented set, including the `@SyscribeStep` fields
of §28); a guard/condition/effect that is
not valid SysML text (e.g. a `<conditional expression>` placeholder); a top-level transition without
`source:`; an `entryAction:` that is neither a name nor a send map; a transition that names a feature
parameter (§41). Nothing is approximated. A `first a then b;` whose endpoint names a
step that was itself commented out is commented too (`successionConnection not exported (endpoint 'b' was
not exported)`), so the exported body never references a step it does not contain.

## 27. Named control steps, standard-library tables, compound units — `REQ-TRS-SYSMLV2-060`..`-066`

**Named steps.** The pinned parser gives `if`/`while`/`loop`/`for`/`assign`/`terminate` no name, so
ingestion synthesizes `if_1`, `while_1`, …. A hand-chosen name is spelled with the action usage that owns
the one statement, and both directions read it:

```sysml
action navigateWaypoints { for waypoint in waypoints { action awaitArrival; } }
```

| SysML v2 | Native |
|---|---|
| `action <name> { <one if/while/loop/for/assign/terminate> }` — no typing, `:>`, `:>>`, multiplicity or `accept`/`send`, exactly one statement in the body | the statement's `subActions:` entry (`IfAction`, `LoopAction`, …) named `<name>`; the synthesized counter is not advanced |
| any other nested `action` usage | `PerformAction` (unchanged) |

`export-sysml` writes the bare statement when the entry's name is the synthesized positional one
(`if_1`, the first bare `if`), and the wrapper above for any other name. Running it over this repository's
`model/` leaves 10 entry comments (8 top-level, down from 10, plus 2 now visible inside the newly exported `navigateWaypoints` and `checkWeather`): they need fields ingestion has no slot for
(`via:`/`referent:`/`valueKind:`/`trigger:`, `loopKind: until`) or a form it reads back in another shape
(`accept: {payload: …}` mapping vs the string form; `and` vs `&&` spelling in a guard), plus 3 successions
commented because an endpoint is among them. All of those are closed by §28: the repository `model/`
now exports with zero such comments.

**Standard-library tables.** Nothing is imported; three small tables answer every reference:
`ScalarValues` (`Boolean`, `String`, `NumericalValue`, `Number`, `Complex`, `Real`, `Rational`,
`Integer`, `Natural`, `ScalarValue`) and `Base` are closed, so a misspelt member is `W043` while every
real one resolves; `ISQ::…Value` quantity names and `SI` unit names/symbols (`kg`, `m`, `s`, `N`, `W`,
`rpm`, `deg`, `Nm`, `ISQ::TorqueValue`, …) are recognised for `W044`'s quantity/unit dimension check; the
remaining standard-library package names are lenient. `export-sysml` emits all of them verbatim.

**Compound units.** A unit built from table units with `*`, `/` and `^` (`N*m`, `m/s`, `m^2`,
`kg*m/s^2`) has a derived dimension, so `W044` checks `unit: N*m` against `ISQ::TorqueValue`. The 0.54
lexer reads `[N*m]` as one token but `[N * m]` as an operator expression that it attaches to the attribute
as a multiplicity; ingestion recovers it as the unit (a bracket after a literal value is a unit), and
export writes `= 4 [N*m]` — an expression, not the quoted name `['N*m']`.

**`W544`.** `part sub : M [3..1];` (and `[-1..2]`, `[1.5..3]`) raises the advisory on the ingested usage;
`[n]`, `[0..n]` and `[0..*]` do not. The multiplicity text itself is stored unchanged.

## 28. Closing the remaining degradations — `REQ-TRS-SYSMLV2-067`..`-072`

**Canonical forms in the read-back check.** `export-sysml` writes an entry only if re-ingesting its text
gives the same entry. That comparison now runs both sides through the form ingestion itself produces,
instead of comparing raw YAML:

| Authored | Read back | Treated as equal |
|---|---|---|
| `accept: {payload: Cmd}` (no `via`) | `accept: Cmd` | yes — the plain string is canonical; a mapping is `{payload, via}` only when a `via:` is present (spec §8.8.3 already defines the string as shorthand for `{payload: …}`) |
| `guard: "a and b"` | `guard: "a && b"` | yes — guards, conditions, assigned values/targets and `for` sequences all pass through ingestion's one expression renderer |
| `value: 10` | `value: "10"` | yes |
| `guard: "<conditional expression>"` | does not parse | no — still a comment |

The authored spelling is what is written to the `.sysml` text; only the comparison is canonical.

**`@SyscribeStep` (deprecated since `REQ-TRS-SYSMLV2-077`..`-079`).** §29 supersedes most of this:
`via`, `to`, a payload-less trigger, `referent` and `until` are native syntax now, and export writes
them that way. The annotation below is still *ingested* for backward compatibility, and still
*written* for the two fields with no SysML syntax: `valueKind` of an assign, and a `trigger` beside a
`payload`. What follows is the original 0.54 description. The pinned 0.54 parser had no syntax for `via` on an action `accept`/`send`, for
`referent`/`valueKind` on an `assign`, for an accept `trigger`, or for an `until` loop. Rather than loosen
the check, those native fields travel in a Syscribe metadata annotation inside the step's own body (the
same family as `@SyscribeDomain`/`@SyscribeImplementedBy`); the statement itself stays plain SysML:

```sysml
send commandDescent : Items::ControlCommand { @SyscribeStep { via = 'controlOut'; } }
action setThrottle {
    assign self := 0.6;
    @SyscribeStep { feature = 'throttlePercent'; valueKind = 'initial'; }
}
action waitForGround {
    loop { accept monitorDescent : Items::GPSFix { @SyscribeStep { via = 'gpsIn'; } } }
    @SyscribeStep { loopKind = 'until'; condition = 'self.altitudeM <= 0.1'; }
}
accept awaitArrival : Items::GPSFix { @SyscribeStep { triggerKind = 'change'; triggerCondition = 'd < 2.0'; } }
```

| Native field | Annotation attribute | Applies to |
|---|---|---|
| `via` | `via` | `AcceptAction`, `SendAction` |
| `trigger: {kind, condition}` | `triggerKind`, `triggerCondition` | `AcceptAction` |
| `referent` | `feature` (the 0.54 lexer drops an attribute spelled `referent`) | `AssignmentAction` |
| `valueKind` | `valueKind` | `AssignmentAction` |
| `loopKind: until` + `condition` | `loopKind = 'until'`, `condition` | an unconditioned `loop { … }` |
| `after` (GH #572, §36) | `'after'` (a reserved word, so quoted) | `AcceptAction` |
| `operation`, `timeout` (GH #572, §36) | `operation`, `timeout` | `SendAction`, `PerformAction` |
| `to`, `via` (GH #572, §36) | `'to'`, `'via'` | `PerformAction` with `operation:` |
| `isParallel: true` (GH #572, §36) | `isParallel = 'true'` | `LoopAction` (on the named-step wrapper) |
| `internal: true` (GH #579, §41) | `internal = 'true'` | a transition (in its body) |
| `accept: {after: d}` / `{when: c}` (GH #579, §41) | `'after'` / `'when'` | a transition |
| `assign:`, and `guard:` when a unit or a feature-parameter placeholder changed its spelling (GH #579, §41) | `'assign'`, `guard` | a transition |
| a `variables:` entry (GH #579, §41) | `variable = 'true'`, `unit`, and `value` when the native value would not read back | an attribute usage of a state def |
| `initialEffect:` (GH #579, §41) | `initialEffect` (the map as JSON) | the state def's body, after the initial `then S;` |

Ingestion reads the annotation back into the same entry fields; a statement that carries one is written
as the named-step wrapper (§27), which owns the annotation, and so never takes a synthesized name. Other
SysML v2 tools see valid SysML and ignore the metadata, so an exported `until` loop reads in them as an
unconditioned `loop` — the condition is in the annotation only. Values must be plain text; any other
extra field, a `via` that is not a string, or a `trigger` with keys other than `kind`/`condition` still
degrades to a comment.

**Reporting.** The summary line ends `behaviour entries degraded to comments: N` (stderr and the trailing
`// ---- export summary ----` block). A repository test (`crates/syscribe-model/tests/sysmlv2_export_ratchet.rs`)
exports every `.md`-native `ActionDef`/`Action`/`StateDef`/`State` in `model/`, `model_auto/`, `model_mg/`,
`model_sil/`, `model_gti/` (the GH #365 worked example, §36, and its state machines, §41) and the
`examples/*/model` roots, and compares the total with a recorded budget, failing when
it grows or shrinks (lower the budget to lock in the gain). Over those roots the budget is 0 since
`REQ-TRS-SYSMLV2-074`: the four guarded `successionConnections:` entries of `model_sil` were the last
degradations, and the 0.57 parser reads `first a if g then b;`.

## 29. Native syntax for step fields, nested kinds, occurrences and dependencies — `REQ-TRS-SYSMLV2-077`..`-085`

The 0.57 grammar parses most of what §28's annotation carried, plus several constructs earlier
sections listed as unmapped.

**Step fields (`-077`..`-079`).** Ingestion reads and export writes:

| SysML v2 | Native entry |
|---|---|
| `accept x : T via p;` / `accept T via p;` | `AcceptAction` `{payload: T, via: p}` |
| `send x : T via p to t;` | `SendAction` `{payload: T, via: p, to: t}` (`to` is a new optional sub-field, spec 8.7.6) |
| `accept after e;` / `accept when c;` / `accept at e;` (bare, or `action n accept ...;`) | `AcceptAction` without `payload`, `trigger: {kind: timeOut, when: e}` / `{kind: change, condition: c}` / `{kind: at, when: e}` (`at` is a new trigger kind, spec 8.7.7); an anonymous one is named `accept_N` |
| `assign a.b := v;` | `AssignmentAction` `{target: a, referent: b}`; a one-segment target has no `referent`. `target: a.b` without `referent` exports as the same statement and is read back as the split form |
| `loop { ... } until c;` | `LoopAction` `{loopKind: until, condition: c}` |

`@SyscribeStep` (§28) is still read, so existing exports ingest unchanged, but it is **deprecated**:
export writes it only for `valueKind` of an assign (no syntax: SysML's `assign` is always `:=`), for
an `AcceptAction` that has both a `payload` and a `trigger` (the SysML accept carries one or the
other), and for the step fields of §36 (`operation`, `timeout`, `after`, `isParallel`), which have no
SysML syntax either. A `message` trigger kind or any other trigger shape with no payload still degrades to a
comment. The repository export ratchet stays at 0.

**Nested kinds and successions (`-080`..`-082`).** A `view`, `viewpoint`, `rendering`, `constraint def`,
`calc`, `metadata def`, `use case` or `verification` member of a `part` usage body is its own native
element under the part usage, as in a package or `part def`. In an action body a succession's own
name and multiplicities map: `succession s [1] first [0..1] a then [1..*] b;` is
`{name: s, multiplicity: "1", afterMultiplicity: "0..1", beforeMultiplicity: "1..*", after: a,
before: b}` (spec 8.4.4), and a guarded succession keeps its name (a guarded succession with
multiplicities is not mapped, the grammar has no slot for them). `then fork f;`, `then decide d;`,
`then join j;` create the control node and an edge from the preceding node; `then accept ...;`,
`then send ...;` and `then if c { ... }` create the `AcceptAction`/`SendAction`/`IfAction` and the
edge. An anonymous `then fork;` has no name to key an edge against and adds none.

**Occurrences and dependencies (`-083`..`-085`).**

| SysML v2 | Native |
|---|---|
| `occurrence def X :> S;` | `OccurrenceDef` (`supertype:`, `isAbstract:`, doc) |
| `individual def X :> S;` | `IndividualDef` |
| `occurrence o : T [m];`, `individual occurrence o : T;` | `Occurrence` (`typedBy:`, `multiplicity:`, `isIndividual: true`, doc) |
| `event occurrence e : T;` | `EventOccurrence` |
| `dependency d from a, b to c;` | `Dependency` `{clients: [a, b], suppliers: [c]}`, each end resolved innermost-scope-first, kept as written when nothing resolves |

`export-sysml` writes the same five native types back (`individual occurrence`, `dependency d from ...
to ...;`). `W543` now counts only the constructs listed in §6.

## 30. Metadata applications and the last small gaps — `REQ-TRS-SYSMLV2-086`..`-097`

**Metadata applications (`-086`..`-088`).** Every form the 0.57 grammar parses lands in the
element's native `metadata:` list (spec 3.8), so `show`, `list --metadata`, `E317`/`E318`/`W045`
and the diagram stereotype banners work on an ingested element exactly as on a hand-authored one:

| SysML v2 | Native `metadata:` entry |
|---|---|
| `@Safety { level = 3; hazardId = "HAZ-042"; }` in a body | `{type: <pkg>::Safety, level: 3, hazardId: "HAZ-042"}` |
| `@Safety;` / `#Safety;` / `#Safety { level = 2; }` in a body | `{type: <pkg>::Safety}` (plus the tagged values) |
| `@s2 : Safety { ... }` | `{type: ..., name: s2, ...}` — `name` is a reserved key, never a tagged value |
| `#Safety part def B;` (package level) | `{type: ...}` on `B` — the prefix applies to the member that follows it |
| `@Safety about A, C;`, `metadata m : Safety about A { level = 1; }`, `metadata Safety about A;` | one entry on each resolvable target; a usage with no `:` typing names its type (the grammar's required typing makes the lone name the type) |
| `metadata m2 : Safety;` at package level | an entry on the `Package` itself |
| `@Safety about Nope;` with no `Nope` in the submodel | kept on the holder as `{type: ..., about: Nope}` and counted once as `metadata` in `W543` |

`type:` is resolved innermost-scope-first against the ingested `MetadataDef`s and rewritten to the
qualified name; a reference that does not resolve (a library type such as
`ModelingMetadata::StatusInfo`, or a genuinely missing def) is kept as written, so the standard-library
names stay recognised and a missing def is the same `E317` a hand-authored element gets. A literal
tagged value keeps its YAML type (integer, real, boolean, string — a quoted restricted name `'x'`
reads as the string `x`); any other expression is carried as its rendered text. A `metadata def`'s
`attribute` members become its `features:`, which is what `W045` checks the keys against. The
reserved `@Syscribe*` annotations keep their fixed field lift (§3, §28) and never appear in
`metadata:`. (A `#T` prefix on a usage inside a definition body, left unmapped here, lifts since
`REQ-TRS-SYSMLV2-099`, §32.)

`export-sysml` writes the list back as annotations in the element's body — `@T;`, `@T { k = v; }`,
`@n : T { ... }`, `@T about Y;` for an entry kept with `about:` — with strings double-quoted and
numbers/booleans bare, and `MetadataDef` elements as `metadata def N { attribute k : T; }`, so an
export re-ingests to the same entries (`type:` rewritten to the exported def's qualified name).

**The last behaviour-body slots (`-089`..`-092`).** Each is an additive native sub-field, read by
ingestion and written by `export-sysml` under the read-back-identically rule:

| SysML v2 | Native |
|---|---|
| `while c { ... } until d;` | `LoopAction {loopKind: while, condition: c, untilCondition: d}` (spec 8.7.6) |
| `fork f { in a; out b : T; }`, `then join j { inout c; }` | `controlNodes: [{name: f, kind: ForkNode, parameters: [{name: a, direction: in}, {name: b, direction: out, typedBy: T}]}]` (spec 8.7.4); a hand-authored parameter with no `direction` exports as `in` |
| `succession s : T first a then b;`, `succession : T [1] first [0..1] a then b;` | `{name: s, typedBy: T, after: a, before: b, ...}` (spec 8.4.4), also on a guarded `succession s : T first a if g then b;` |
| `first a then b;` / `succession s : T first a then b;` in a `part def` or `part` body | `successionConnections:` on the `PartDef`/`Part` (spec 8.4.4 now admits the field there); written back inside the part body |

**Structure (`-093`..`-095`).**

| SysML v2 | Native |
|---|---|
| `dependency from a to b;` (anonymous) | `Dependency` named `dependency_N` — N from 1 in source order within the owning scope, skipping a name already taken, the same convention as `accept_N`/`if_N`; exported in the named form |
| `snapshot occurrence o : T;`, `individual timeslice occurrence o;` | `Occurrence` with `isPortion: true`, `portionKind: snapshot`/`timeslice` (spec 3.2); exported as `snapshot`/`timeslice` (the spec's default) after `individual` |
| `alias n for P::X;` at a file's root | an `aliases:` entry on the `sysmlSubmodel:` anchor package's own `_index.md` element (`{name, shortName?, for}`, the §24 shape) |

**Expression payloads (`-096`).** `send new Cmd() via p;` ingests with the expression text as the
step's name and payload; export now writes it back unquoted, as `send new Cmd() via p;`, whenever the
text parses as an expression that ingestion renders identically, and reserves the single-quoted
form (`accept 'odd name';`) for genuine restricted names.

**The final unmapped list (`-097`).** `W543` counts exactly the kinds in §6 — `actor`, `filter`,
`KerML declaration` (every KerML-only member kind, which includes `classifier`/`feature`/`inv`
forms that were silently invisible before), `metadata` (unresolved `about` only), `other package member` (package-level usage/relationship members, user-defined
keyword declarations and parser-unsupported grammar, all previously silent), `textual representation`,
and the unresolved `satisfy`/`include`. (`root-level member`, also in this list at the time, stopped
counting with `REQ-TRS-SYSMLV2-098`, §31; `qualified package` was added by `REQ-TRS-SYSMLV2-100`, §32,
whose audit also found that the parser does keep a `#T` prefix inside a definition body.)

## 31. Bare root-level members — `REQ-TRS-SYSMLV2-098`

A `.sysml`/`.kerml` file need not wrap its content in a `package`. The anchor package (the
`sysmlSubmodel: true` `_index.md`) *is* the package every file's root-level content belongs to, so
the file root is treated as the anchor's own body — exactly the same path a package body takes:

| At the file root | Native |
|---|---|
| `part def X;`, `requirement def R;`, `part p : X;`, any other mapped definition or usage | `<anchor>::X` — the same element, with the same fields, the same member inside a `package` gets; same-named content merges across files (§2) |
| `#T part def X;` | `{type: T}` on `X` (§30) |
| `satisfy R by X;` | `R` appended to `X`'s `satisfies:` (§24) |
| `metadata m : T;`, `@T;`, `@T about X;` | an entry on the anchor's own element, or on the resolvable `about` target; an unresolved target stays on the anchor and counts as `metadata` (§30) |
| `doc /* ... */` | appended to the anchor's documentation, after the `_index.md` body |
| `alias n for X;` | `aliases:` on the anchor (`REQ-TRS-SYSMLV2-095`, §30) — now a consequence of the general rule |

`export-sysml <anchor>` writes an `<anchor>::X` back as a direct member of the anchor package's
body (`package S { part def X; ... }`), so a root-level member round-trips. `W543` no longer has a
`root-level member` kind: a root member that maps to nothing counts under exactly the kind it would
count under inside a package (`actor`, `filter`, `KerML declaration`, ...).

## 32. The section 6 audit — `REQ-TRS-SYSMLV2-099`/`-100`

A line-by-line check of §6 against the 0.57 AST and `ingest.rs` found two claims that were not
true and two members that vanished without a count.

**`#T` prefixes on usages (`-099`).** The parser does keep a `#T` prefix inside a definition body —
in one of two shapes, depending on the usage kind — and ingestion was dropping both. Each now lifts
the same `{type: T}` entry a package-level `#T part def B;` already receives (§30), wherever the
usage is declared (file root, package body, definition or usage body):

| SysML v2 | Parser shape | Native |
|---|---|---|
| `#Safety part a : A;`, and `item`/`port`/`connection`/`occurrence`/`constraint`/`view`/analysis-case usages | an extension keyword on the usage's own occurrence prefix | `metadata: [{type: <pkg>::Safety}]` on `a`, ahead of the body's own applications |
| `#Safety attribute x : Real;`, and `action`/`state`/`interface`/`requirement`/`flow`/`allocation`/`ref` usages | a bodiless `#Safety` member immediately before the usage | the same entry on `x` |
| `#Safety actor A;` | a bodiless member before a member that maps to nothing | dropped; the actor counts (§6) |

`export-sysml` writes the entry as `@<T>;` inside the usage's body, so an export re-ingests to the
same entry.

**Package-level members never silently dropped (`-100`).** A package-level `calc estimate [1];` (a
usage shape the parser cannot read as a `calc def`) maps to `Calculation`, as it already did inside
a part body. A package declared with a qualified name (`package A::B { }`) — which the parser
accepts and the language gives no meaning to — is counted once as `qualified package` and its
members are not ingested, instead of vanishing; an anonymous `package`/`alias` turned out to be a
parse error in 0.57, so `alias` is no longer a listed kind. The §6 preamble no longer claims every
body member has a native target: members inside a mapped definition's body that are outside the
mapped set are skipped and not counted, and §6 says which.

## 33. Body wiring, directions, `ref`, conjugation and per-member parse recovery (GH #203)

Inside a `part def`/`part` body these members used to be dropped without a trace; they now map onto
existing fields of the owning element:

| SysML v2 | Native |
|---|---|
| `connect a.p to b.q;` (anonymous) | a `connections:` entry `{from, to}`, endpoints qualified exactly like a named `connection` usage (§8, §10; a tail inherited from the type is truncated to the head usage with `W542`) |
| `bind a.p = b.q;` / `binding n : T bind ...` | a `bindingConnections:` entry `{name?, typedBy?, left, right}` |
| `perform action drive;` / `perform action d : Drive;` / `perform Drive;` | a `performs:` entry — `{name}`, `{name, typedBy}`, or the string shorthand `Drive`; `:> S`, `[m]` and `:>> R` add `subsets:`, `multiplicity:` and `redefines:` (§34) |
| `exhibit state s;` / `exhibit state s : Run;` / `exhibit Run;` | `exhibitsStates: [<owner>::s]` (a `State` child `s` is synthesized, `typedBy: Run`) / the referenced state qname |
| `interface i : PI connect a ::> e1.p to b ::> e2.q;` | the `Interface` element `i` (`typedBy: PI`) **and** a named, typed `connections:` entry on the owner: `ends: [{end: a, binds: ...::e1}, {end: b, binds: ...::e2}]` (`from`/`to` when the ends are unnamed) |
| `end a : PP;` in an `interface def` | `ends: [{name: a, typedBy: PP, isEnd: true}]` (needs two; see §6) |
| `port p : ~PP;` / `end b : ~PP;` | `isConjugated: true` on the port / end entry; `typedBy: PP` |
| `in item x : Real;` | `direction: in` on the `Item` (also `port`/`part`/`attribute` usages; a keyword-less `out x : T;` is an `Attribute`, §34) |
| `ref part helper : Eng;` | `isReference: true` |
| nested `attribute`/`item`/`port`/`part` in a port usage or `port def` body | child elements (they were never walked before) |

**Per-member parse recovery.** One unparsable member no longer discards the whole file. The strict
parse is tried first; on failure the parser's recovering entry point supplies a partial tree and one
diagnostic per bad member, and each becomes its own `W541` carrying the line and column
(`... at line 3, column 14: ... (the unparsable member was skipped; the rest of the file was
ingested)`). When nothing but a lone error node survives (an unbalanced brace swallows the whole
declaration) the file is still reported as one `W541` and contributes nothing, as before.

## 34. Redefinition shorthand, directed features, action parameters and flows — `REQ-TRS-SYSMLV2-101`..`-108`

Found by authoring SysML v2 directly (GH #555..#558, `PI-SYSMLV2-READ-001`): forms the
official SysML-v2-Release examples use that the reader used to drop.

| SysML v2 | Native |
|---|---|
| `attribute :>> mass = 1000 [kg];` / `part :>> engine;` / `part redefines engine { ... }` / `port :>> p;` / `item :>> shape;` | an owned `Attribute`/`Part`/`Port`/`Item` named after the redefined feature (`<owner>::mass`), `redefines: mass`, `value: 1000`, `unit: kg` |
| `redefines mass = 5000 [kg];` / `:>> mass = 5000 [kg];` (no kind keyword) | an owned `Attribute` `mass` with `redefines:`, `value:`, `unit:` |
| `capacity : Real;` (no kind keyword) in a `part def`, `part` or `item def` body | an owned `Attribute` with `typedBy:` |
| `out cmd : Cmd;` / `in :>> v = 3;` in a `port def`, `port` or `part` body | an owned `Attribute` with `typedBy:` and `direction: out` (plus `multiplicity:`, `subsets:`, `redefines:`, `value:` when written) |
| `in attribute ack : Cmd;` | `direction: in` on the `Attribute` |
| `in x : T;` / `out y : T;` / `in attribute z : T;` in an `action def` or `action` body | the action's `parameters:` entries `{name, typedBy, direction}` (§8.7.2) |
| `action a { out x : Cmd; }` / `action a : A { in x = 3; }` in an action body | the `parameters:` of the `subActions:` entry `a` — `{name, typedBy, direction}`, plus `value` (expression text) for a binding |
| `flow f from a.x to b.x;` / `message m from a.x to b.x;` / `flow of T from a.x to b.x;` in an `action def`, `action` or `interface def` | a `flowConnections:` entry on that element: `{name?, from: a.x, to: b.x, kind: streaming\|message, item?: T}`, endpoints as written |
| `succession flow g from a.x to b.x;` in an action body | the `flowConnections:` entry with `kind: succession`, and `successionConnections: [{after: a, before: b}]` — the flow also orders the two steps |
| `perform action drive :> Drive;` / `perform action takePicture[*] :> PictureTaking::takePicture;` | `performs: [{name: drive, subsets: [Drive]}]` / `[{name: takePicture, multiplicity: "*", subsets: [PictureTaking::takePicture]}]` |

```sysml
package P {
    part def Base { attribute mass : Real; part engine : Base; }
    part def Truck :> Base {
        redefines mass = 5000 [kg];          // Truck::mass, redefines: mass, value: 5000, unit: kg
        part redefines engine { attribute rpm : Real; }   // Truck::engine (redefines: engine) owns rpm
    }
    port def CmdPort { out cmd : Cmd; }      // CmdPort::cmd, typedBy: Cmd, direction: out
}
```

**The keyword `redefines` without a kind keyword.** `sysml-v2-parser` 0.57.0 rejects, and 0.62.0
still rejects, a member that starts with the keyword `redefines` in a `part def`, `item def`/`attribute
def`, `action def`, `state def`, `interface def` and `connection def` body (`unexpected keyword`, or on
0.62 for an `item def`/`attribute def` body an unexpected token at the keyword — it accepts the same
member spelled `:>>`, and accepts the keyword in a `part` usage body). Until the parser accepts it, the reader respells exactly the members
the parser rejected as `:>>` padded to the same width and parses again, so the member is read and
every line and column in a `W541` still points into the file on disk. A member that still does not
parse is reported as `W541` as before.

**Since GH #568** (`REQ-TRS-SYSMLV2-105`..`-108`):

| SysML v2 | Native |
|---|---|
| `interface link : CmdIf connect a.p to b.q { flow of Cmd from p.cmd to q.cmd; }` | a `flowConnections:` entry on the `Interface` `link`, shaped as for an `interface def` |
| `in item fuel : Fuel;` / `out part tanks : Tank[2];` in an `action def` or `action` body | the action's `parameters:` entries `{name, type: Item|Part, typedBy, direction, multiplicity?}` (`type:` since GH #569), not child elements (an undirected `item note : Fuel;` stays a child `Item`) |
| `action pump { in item x : Fuel; }` in an action body | the `parameters:` of the `subActions:` entry `pump` |
| `perform action drive :> Drive;` / `action pic :> PictureTaking::takePicture;` in an action body | `subActions: [{name: drive, kind: PerformAction, subsets: [Drive]}, ...]` (§8.7.3 `subsets`, checked by `E115`, a use for `W007`) |

A derived `Sequence` diagram whose subject is a part follows a `performs:` entry named only by
`subsets:` (as `perform action drive :> Drive;` is read), resolving the target from the part's
namespace outwards; a performed `Action` usage with no sub-actions of its own shows its
definition's steps.

**Export.** `export-sysml` writes a sub-action's `parameters:` back as the step's body (`action a {
out x : Cmd; }`), its `subsets:` as `action n :> S;`, and a `performs:` entry's `subsets:` as
`:> S`. A `kind: succession` flow is written as `succession flow [n] from a.x to b.y;`; in an action
body the `successionConnections:` entry `{after: a, before: b}` it implies is left out (the flow
already says it), so ingest → export → ingest gives back the same `flowConnections:` and
`successionConnections:`. The `flowConnections:` of an `InterfaceDef` or `Interface` are written into
its body. None of these is reported as a dropped field any more.

**Since GH #569** (`REQ-TRS-SYSMLV2-105`..`-107`):

| SysML v2 | Native |
|---|---|
| `in item fuel : Fuel;` / `out part tanks : Tank[2];` in an action body (or a sub-action's) | the `parameters:` entry also keeps the usage kind: `{name: fuel, type: Item, typedBy: Fuel, direction: in}` / `{name: tanks, type: Part, ...}`; `type:` names the usage kind as on a `features:` entry (`ADR-SYS-FMT-001`). An attribute or keyword-less parameter has no `type:` |
| `perform action drive[2] :> Drive;` / `action spin[*] : Drive;` in an action body | the `subActions:` entry keeps `multiplicity: "2"` / `"*"` (§8.7.3) |

`export-sysml` writes a parameter with `type: Item` or `type: Part` as `in item fuel : Fuel;` /
`out part tanks : Tank [2];` (an action's own `parameters:` and a sub-action's), and a sub-action's
`multiplicity:` as `action drive : T [2] :> S;`; ingest → export → ingest gives back the same
entries.

**Anonymous interface usages** (GH #569, `REQ-TRS-SYSMLV2-105`). An anonymous `interface` usage
in a part body (`interface : CmdIf connect a.p to b.q { flow of Cmd from p.cmd to q.cmd; }`,
`interface connect a.p to b.q { ... }`) is read as its owner's `connections:` entry, and that entry
holds the usage's flows as its own `flowConnections:`, shaped as an `Interface`'s and with the
endpoints as written:

```yaml
connections:
  - typedBy: CmdIf
    from: P::Sys::a::p
    to: P::Sys::b::q
    flowConnections:
      - {from: p.cmd, to: q.cmd, kind: streaming, item: Cmd}
```

The flows are not lifted onto the owner's `flowConnections:`: they are features of the interface
usage, and their endpoints name the interface's ends, not the owner's features. `export-sysml`
writes such an entry back as `interface : CmdIf connect a.p to b.q { flow of Cmd from p.cmd to q.cmd; }`,
and ingest → export → ingest gives back the same entry. No name is invented for the usage.

**Still not read.** A flow with no endpoints (`flow f : FlowDef;`) in an action, an `interface def`
or an `interface` usage (named or anonymous) is counted as `flow` in `W543`, once per flow. An
anonymous `interface` usage outside a part body (at package level) has no owner to hold its
`connect`, so its flows are counted as `flow (anonymous interface)`. The other members of an
anonymous usage's body (`ref` redefinitions, `end` features, ports, `perform`, attributes, parts)
are counted as before; name the interface usage to have them read.

## 35. `sysml-v2-parser` 0.62

The reader moved from `sysml-v2-parser` 0.57.0 to 0.62.0. The newer grammar accepts more of SysML
v2, so files that raised `W541` on 0.57 now load: across the 252 files of the SysML v2 release corpus,
249 load with no `W541` (221 on 0.57). Every construct that now parses is either read into the native
construct its older form produced or counted into `W543`; none is dropped silently.

**Read, as the older form was.**

| SysML v2 | Native |
|---|---|
| `connect (a, b, c);` (n-ary connect statement) | one `connections:` entry with three `ends:`, as `connection ... connect (a, b, c)` gives |
| `action stop terminate;`, `action s assign x := 1;` (a named terminate/assign node) | a `subActions:` entry carrying the declared name instead of `terminate_N`/`assign_N` |
| `perform a;` in an `action` usage body | a `PerformAction` sub-action, as in an `action def` body |
| `then while ...`, `then loop ...`, `then for ...` | the loop sub-action and the succession to it |
| `return <expr>;` in a `calc def`/`constraint def` body | the `body:`/`expression:` text |
| `status : Status;` and `ref c : C;` in a `metadata def` body | `features:` entries, as `attribute status : Status;` is |
| `#T { k = v; }` members written without a keyword | the application's tagged values |
| a part, item, attribute or interface usage in an interface (def/usage) body; a part, item, view, viewpoint or rendering def, or a case/analysis/use case/verification usage in an action body; an action, state, calc or constraint def/usage in a connection def body; a case or concern usage in a part usage body; a concern usage in a part def body; an attribute, part or item usage in a view (def) body | the same nested element as in a part body |
| a namespace-level `calc c : T;` | a `Calculation` typed by `T` (0.57 read it as a `CalculationDef`) |
| `allocate logical ::> a to physical ::> b` | `allocatedFrom: [a]`, `allocatedTo: [b]` — the subsetted elements (0.57 kept the end names `logical`/`physical`, which name no element) |

**Counted in `W543`** (kind in brackets): a `references`/`crosses` clause on a usage
(`reference subsetting`, `cross subsetting`) — since §38 only where the usage becomes an entry, not an
element; a package nested in an action, part usage, state,
occurrence or requirement body (`nested package`); a user-defined-keyword declaration in a body
(`extended usage`); a port, item, occurrence, connection, interface, allocation, flow, view or
rendering usage in a state body (`state structure member`; since §37 the state's children, or `sub-state member` in a sub-state); an action-body statement in a case body
(`case action member`) or constraint body (`constraint member`, `constraint action member` since §37); a succession in an interface usage
or view body (`succession`); a variant in a case, view or variant body (`variant`); a `perform` or
`exhibit state` in a connection def body; a keyword-less reference usage, `perform` or `port` in an
occurrence body; and an anonymous `alias for X;` (`alias`).

Several of these are mapped since GH #577 (§37): a package nested in a body, the usages of the
outermost state's body, behavioural and case variants, and the `perform`/`port`/keyword-less usages of
an occurrence body.

**Changed on export.** The 0.62 grammar refuses some text the exporter used to write, so the writer
changed to forms 0.62 reads back identically: an `isFinal` sub-state is written
`transition first s then done;` (0.62 removed `final s;`; the reader turns exactly that transition back
into `isFinal: true`); a qualified behaviour reference is `entry M::Open;` (not `entry action M::Open;`);
a non-public import is `private import`; a verification case's `verifies:` is written inside
`objective { verify X; }`; a calc's binding is `binding b of l = r;`; and a name that 0.62 reserves
(`via`, `state`, `derived`, `standard`, ...) is quoted.

**Now a parse error.** An `import` without a visibility keyword (`import X::*;`) and a reserved keyword
used as an unquoted name raise `W541` on 0.62; write `private import` / `public import` and quote the
name (`'state'`).

## 36. Operation calls, `after:`, call timeouts and loops in export — `REQ-TRS-SYSMLV2-109` (GH #572)

`export-sysml` writes four step forms that used to degrade to comments, so `model_gti`'s
`Behavior::ReportFault` (the GH #365 sequence-diagram example) exports with no comment and the export
ratchet covers it at a budget of 0. Each is written as native SysML as far as SysML v2 goes; the rest
travels in the step's `@SyscribeStep` annotation (§28), which ingestion folds back. Every form is
checked by re-parsing, as in §26: one that would not read back identically is still a comment.

| Native entry | SysML v2 text | Read back |
|---|---|---|
| `{name: latch, kind: PerformAction, operation: Sup::enterFault, parameters: [{name: reason, value: "7"}]}` | `action latch : Sup::enterFault { in reason = 7; @SyscribeStep { operation = 'Sup::enterFault'; } }` | the same entry: the typing restates the operation and is dropped, the `in` bindings are the arguments |
| `{name: logFault, kind: SendAction, operation: EventLog::record, to: Logger, parameters: [{name: code, value: "7"}]}` | `send logFault : EventLog::record to Logger { in code = 7; @SyscribeStep { operation = 'EventLog::record'; } }` | the same entry (a `payload:` that restates the operation is dropped; a real `payload:` is the send's type and kept) |
| a call's `timeout: "50 ms"` | `timeout = '50 ms';` in the annotation | `timeout: "50 ms"` |
| a perform call's `to:`/`via:` | `'to' = '…';` / `'via' = '…';` in the annotation | `to:`/`via:` |
| an argument `value: "2 s"` | `in hold = 2 [s];` | `value: "2 s"` |
| `{name: settle, kind: AcceptAction, after: "500 ms"}` | `action settle accept after 500 [ms] { @SyscribeStep { 'after' = '500 ms'; } }` | `after: "500 ms"`, no `trigger:` |
| `{kind: AcceptAction, payload: Rearm, via: comms, after: "2 s"}` | `accept awaitRearm : Rearm via comms { @SyscribeStep { 'after' = '2 s'; } }` | the same entry |
| `{kind: LoopAction, condition: "pending > 0", body: […]}` (no `loopKind`) | `while pending > 0 { … }` | `loopKind: while` spelled out — the format's default, the one difference |
| `{kind: LoopAction, body: […]}` (no `loopKind`, no condition) | `loop { … }` | `loopKind: loop` |
| `isParallel: true` on a loop | `action fanOut { while n < 4 { … } @SyscribeStep { isParallel = 'true'; } }` | `isParallel: true` |

**Why typed actions.** SysML v2 has no operation: the export writes `operations:` nowhere (they are not
a SysML-semantic field), so the call is the step typed by the operation it calls, which is the form a
SysML tool reads as "perform this behaviour". Another tool sees a valid typed action or send with its
input bindings and ignores the annotation; Syscribe reads the annotation and gets the call back. A
`SysML v2` text authored by hand may use the same form: an `action n : X { in a = 1; @SyscribeStep {
operation = 'X'; } }` ingests as a call.

**What still degrades.** An argument with fields other than `name`/`value`, a payload-less `after:`
beside a `trigger:` or `via:`, a non-boolean `isParallel`, or a value that does not read back as written
(a duration in another notation than `<number> <unit>` or an expression) stays a comment.

## 37. Body members 0.62 parses, mapped or counted — `REQ-TRS-SYSMLV2-110` (GH #577)

A member is mapped where Syscribe has a target that `export-sysml` writes back as text the reader
turns into the same elements and fields; the exporter already writes an element's children, packages
included, inside its body. Everything else in these bodies is counted in `W543` under its own kind,
none is dropped silently.

**Mapped.**

| SysML v2 | Native | Written back as |
|---|---|---|
| `part`, `attribute`, `item`, `port`, `occurrence`, `connection`, `interface`, `allocation`, `flow`, `view`, `rendering`, `action`, `constraint` or `requirement` usage, or `in x : T;`, in a `state def`/`state` body | the state element's child element, as in a part body | the usage inside the state's body |
| `package Q { … }` in an action, part (def or usage), state, occurrence or requirement body | a `Package` `…::Owner::Q` owned by that element (as a package directory under the element's directory is); its `satisfy` statements are lifted as at the top level | `package Q { … }` inside the owner's body |
| `variant action a : A;`, `variant requirement`, `variant state`, `variant calc`, `variant constraint`, a variant case/analysis/verification/use case | the usage of that kind with `isVariant: true` and `variantOf:` the variation, as a part variant | `variant action a : A;` … |
| the bare `variant a;` naming a sibling usage of the variation, declared before or after it (GH #613) | the sibling usage marked `isVariant: true` with `variantOf:` the variation; no element of its own | `variant part a : X;` |
| `action n while c { … }`, `action n loop { … }`, `action n for i in s { … }` | a `LoopAction` named `n` (before: `while_1`, `loop_1`, `for_1`) | `action n { while c { … } }` |
| an `action`, `calc`, `attribute`, `part`, `requirement`, named `flow` or case usage, `in x : T;` or `attribute def` in a case, analysis, verification or use case body | the case's child element | the usage inside the case's body |
| a `port`, `attribute`, `part`, `item`, `occurrence`, `state`, `connection` or named `flow` usage, a keyword-less feature (`in cap : Real;`) or a package in an `occurrence def`/`occurrence` body | the occurrence's child element | the usage inside its body |
| `perform action run : A;` in an `occurrence def`/`occurrence` body | a `performs:` entry | `perform action run : A;` |
| `end a : X;` in a `connection def` body | an `ends:` entry (a lone end is counted, as for an `interface def`) | `end a : X;` |
| a `part` or `occurrence` usage in a `connection def` or named `connection` body | the connection's child element | the usage inside its body |
| a `view`, `rendering` or `viewpoint` usage in a view body | the view's child element | the usage inside its body |

**Counted** (`W543` kind in brackets): a usage in a sub-state, which is a `subStates:` entry and owns
no elements (`sub-state member`); a `succession`, `ref` or `assert constraint` in a state body
(`succession`, `reference usage`, `constraint member`; since GH #581 a named `assert constraint` and `first start then s;` map, §39); `variant perform x;` (`variant perform`), a
bare `variant a;` naming no sibling usage of the variation, or a qualified path (`variant reference`), and the body of a bare `variant a { … }` (`variant reference body`); a `references`/`crosses` clause on a step,
loop-node, `perform`, guarded-succession, flow, subject, `end` or literal declaration (`reference
subsetting`, `cross subsetting`); the end-feature names of an allocation (`allocation end name`) and
the ends of an n-ary one (`n-ary allocation end`); an action-body statement in a case body (`first`,
`then`, `assign`, `for`, `then use case`: `case action member`), a case's `return` member (`case return
member`) and result expression (`case result expression`), a `ref` (`reference usage`) or `assert
constraint` there; a feature, nested constraint, `require`, return declaration or alias in a constraint
body (`constraint body member` — since GH #581 the exporter writes a constraint's children before its
expression, and features and named nested constraints map, §39) and an action-body statement there
(`constraint action member`); every member
of a flow or allocation body (`occurrence body member`, `end feature`, `flow`, `bind`, `succession`,
`satisfy`, `allocate`, …); a `ref`, `connect`, `succession` or `assert constraint` in a connection body;
an `end port` in an interface usage body (`port` — a child port would export as a plain `port`, which
0.62 rejects there); and a `ref` or alias in a view body.

**Open, for the owner.** Reference and cross subsetting, allocation end names and n-ary allocations
had no format field. The owner decided in GH #580: reference and cross subsetting are the
`references:`/`crosses:` usage fields (§38); allocation end names and n-ary allocations stay counted.

Measured on the SysML-v2-Release corpus: still 249 of 252 files without `W541`; 4721 elements (4408
before), none lost; `W543` 337 (189), the rise being members that were dropped with no count before.

## 38. `references:`, `crosses:` and `loopKind: loop` — `REQ-TRS-SYSMLV2-111`, `REQ-TRS-FMT-006` (GH #580)

Two owner decisions from GH #577.

**Reference and cross subsetting.** A usage carries SysML v2 reference subsetting as `references:` and
cross subsetting as `crosses:`, two lists beside `subsets:` (spec §3.3). Ingestion fills them for every
usage that becomes an element (part, attribute, port, item, occurrence, action, state, requirement,
constraint, calc, enumeration, connection, view, rendering, allocation, a named flow, a keyword-less
feature); `export-sysml` writes each target with its own keyword, never as `:>`:

| SysML v2 | Native | Written back |
|---|---|---|
| `part b : X references a;` / `part b : X ::> a;` | `references: [a]` | `part b : X references a;` |
| `part c : X crosses a;` / `part c : X => a;` | `crosses: [a]` | `part c : X crosses a;` |
| `port p3 : P ::> p.p1;` | `references: [p.p1]` | `port p3 : P references p.p1;` |

A target resolves like a `subsets:` target (unresolved: `E112`); one written as a feature chain
(`p.p1`) is checked by its first segment. The fields are `W047` on a non-usage, and are structural edges
of the element (`references`, `crosses`) in the model graph and are tracked as suspect links, as
`subsets:` is. A clause on a declaration that becomes an entry (a `subActions:` step, a
loop node, a `perform`, a guarded succession, a subject, an `end` or literal declaration) or nothing
(an anonymous usage) stays counted in `W543`.

**`loopKind: loop`.** The bare `loop { … }`, which ingestion already read into `loopKind: loop`, is now
part of the vocabulary (`while | until | for | loop`): it validates, `E117` rejects it with a
`condition:`, and `E887` rejects it in an executable `ActionDef` because it never ends. The action
diagram labels the container `name [loop]`.

Measured on the SysML-v2-Release corpus: still 249 of 252 files without `W541`; 4721 elements, none
lost; `W543` 335 (337 before): `reference subsetting` 3 → 1 (the remaining one is an anonymous
`attribute ::> m = …;`, which has no identity), `cross subsetting` 0 → 0.

## 39. Constraint, calc, requirement and action body members — `REQ-TRS-SYSMLV2-112` (GH #581)

GH #581 broke the largest `W543` kinds down by syntactic shape and mapped the shapes that have a
target `export-sysml` writes back as text the reader turns into the same elements and fields. No format
field was added.

**Exporter.** A constraint's or calc's result expression is the last member of its body, so the
exporter now writes the element's children before it; before, children written after the expression
did not read back. An `Attribute` that redefines a feature no longer gets a type inferred from its
value: `:>> x = 5;` is written back as `attribute x :>> x = 5;`, not with an invented
`ScalarValues::Integer` (it has the redefined feature's type, REQ-TRS-FMT-004). A calc's `returnType:`
is no longer reported as dropped when its `return r : T;` parameter is written.

**Mapped.**

| SysML v2 | Native | Written back as |
|---|---|---|
| `attribute a : T;`, `part p : P;`, `b : T;`, a named `constraint c : D { … }` in a `constraint def`/`constraint` body | the constraint's child element | the usage before the expression |
| `assert constraint c1 : C;`, `assert not constraint c2 { … }` (named) in a part, state, case, occurrence, connection def, action or calc body | a child `Constraint` with `isAsserted: true` (and `isNegated: true`) | `assert [not] constraint c …` |
| an `attribute`/`part` usage, `b : T;`, a named `calc`/`constraint`, a `calc def` or a package in a `calc def`/`calc` body | the calc's child element | the usage before the result expression |
| an `attribute` usage or def, `b : T;`, a named `requirement`/`calc`/`constraint`, a `requirement def`, a `port`/`part`/`item`/`action`/`state` usage or a dependency in a requirement, concern or viewpoint body | the element's child | the usage inside its body |
| an undirected `attribute`, `:>> x : T;`, a named `calc`/`occurrence`/`state`, an `action def` or a dependency in an action body | the action's child (a directed one stays a parameter, a step a step) | the usage inside its body |
| `item def S;` in a case, analysis, verification or use case body | the case's child `ItemDef` | `item def S;` inside its body |
| `event occurrence e;` (named) in a `port` usage body | the port's child `EventOccurrence` | `event occurrence e;` |
| `first start then off;` in a state body, `off` a named sub-state there | `isInitial: true` on `off` | `then off;` after the entry action |
| `T1 = 10.0 [N*m];`, `kpl : DerivedUnit = km / L;` at package level | an `Attribute` of the package, as in a part body (GH #555) | `attribute T1 = 10.0 [N*m];` |

**Counted** (`W543` kind in brackets), in a requirement body: a `require`/`assume` member (`require
constraint`), `frame`, `concern`, an actor (`requirement actor`), `variant`, `ref`, `allocate`,
`satisfy`, `succession`, `perform`, `connect` and an anonymous nested usage (`requirement body member`);
in a calc body: an action-body statement (`calc action member`), an anonymous nested calc (`calc body
member`), a KerML member, a flow and an alias; in an action body: `bind`, `variant`, `ref`, a transition
(`action body transition`), a metadata usage (`action body metadata`) and an anonymous `calc` or
`occurrence`. An anonymous `assert constraint { … }` and the shorthand `assert c { … }` declare no
element and stay `constraint member`.

A kindless `ref` usage, the action flow of a case body and anonymous `require`/`assume` members were
mapped in the second part of GH #581; see §40.

Measured on the SysML-v2-Release corpus: still 249 of 252 files without `W541`; 4922 elements (4721
before), none lost; `W543` 336 (335): 79 findings mapped (`constraint body member` 38 → 0, `constraint
member` 32 → 21, `occurrence` 18 → 9, `succession` 17 → 9, `other package member` 33 → 22, `reference
usage` 60 → 59, `case action member` 45 → 44) and 80 members that were dropped with no count now counted
(`require constraint` 43, `bind` 14, `frame` 7, `variant` 5, …).

## 40. Kindless `ref`, case action flow and anonymous `require`/`assume` — `REQ-TRS-SYSMLV2-113`, `REQ-TRS-FMT-007` (GH #581)

The second part of GH #581 maps three shapes that §39 left counted, as the owner decided.

**Kindless `ref`.** A `ref` usage with no kind keyword is an `Attribute` with `isReference: true`,
wherever it appears: a part, port, connection, interface, flow, occurrence, state, view, action,
requirement or case body. The attribute carries `typedBy:`, `direction:`, `redefines:`, `subsets:`,
`multiplicity:` and `value:`. A value that is not a literal is kept as its expression text when it is a
feature chain or an expression, as in `ref lugBolts [24] = chs.w.lb;`. The export writes the attribute
back as `[in|out|inout] ref name [: T] …`, with no `attribute` keyword. When the attribute redefines a
feature of its own name, the export writes the shorthand `ref :>> name …`. The `ref`'s body members
become its children, as a part usage's body members do.

**Case action flow.** A case, analysis, verification or use case, as a definition or a usage, may carry
the `ActionDef` action-flow fields `subActions:`, `controlNodes:` and `successionConnections:` (§8.7 of
the format spec, `REQ-TRS-FMT-007`). The reader fills them from the body as it does for an action body:
`first start;`, `then action a { … }`, `then use case u { … }`, `fork`/`join`/`merge`/`decide`, `for` and
`assign`, and `then done;`. A named action or use case that a `then` declares is the case's child
element. `export-sysml` writes the flow after the subject, actors and objective and before the result
expression, and it reads back to the same fields. In native files the fields are checked as on an
`ActionDef`: step and node kinds (`E117`), unknown sub-action keys (`W938`), unresolved types (`E115`) and
succession endpoints (`E116`). A case is never executable, so `E883`/`E884`/`E887` do not apply.

Two corrections came with this. Each also applies to action bodies:

- A bare `first start;` now names the node that the next `then` leaves from. Before, the `then` that
  followed it was lost.
- A `then x;` that only names a node no longer moves the source of the next `then`, as SysML v2 §7.17.4
  requires. `fork f; then a; then b;` is now `f → a` and `f → b`, not a chain.

An `E116` endpoint may also be `start`, `done`, or a child element of the action or case.

**Anonymous `require`/`assume`.** `require constraint { expr }`, `assume constraint { expr }` and
`require constraint : T;` in a requirement def or usage body are `requires:`/`assume:` entries with no
`name:`. A named one keeps its `name:`. `export-sysml` writes an entry without a name anonymously, where
it used to invent `assume1`.

**Counted.** These kinds stay counted in `W543`; they are not pending work:

- A `ref` with no name and no redefinition, or with a prefix such as `derived` (`reference usage`).
- A `ref` value that is a bare name (`reference value`).
- A `require`/`assume` member with a doc or in the reference form `require c;`, and one in a concern or
  viewpoint body, which `REQ-TRS-SYSMLV2-023` keeps without `requires:` (`require constraint`).
- `frame` and `concern` in a requirement body.
- The succession from a step to a `then include` (`case action member`). The include itself is the
  case's `includes:` entry.
- A succession in an interface or occurrence body.

Measured on the SysML-v2-Release corpus: still 249 of 252 files without `W541`; 4996 elements (4922
before), none lost; `W543` 220 (336): `reference usage` 59 → 1, `case action member` 44 → 8, `require
constraint` 43 → 19. `constraint member` went from 21 to 23: two anonymous `assert constraint`s sit in
`ref :>> start { … }` bodies that are now read, and they stay counted.

## 41. Executable state machines in export — `REQ-TRS-SYSMLV2-114`, `REQ-TRS-SYSMLV2-115` (GH #579)

`export-sysml` writes the fields of an executable state machine ([State machines](state-machines.md#executing-a-machine))
that used to degrade a transition to a comment, so the state machines of `model_gti` export and read
back, and the export ratchet covers the whole of `model_gti` at a budget of 0. Each field is native SysML
v2 where the language has a form for it; the rest travels in `@SyscribeStep` (§28) inside the
transition's own body. Every transition is checked by re-parsing, as in §26, on its own, so one that
would not read back is a comment and its substate is still exported.

| Native field | SysML v2 text | Read back |
|---|---|---|
| `accept: {payload: GridSample, via: samples, as: s}` | `accept s : GridSample via samples` | the same map; a payload with a name and a type is always read with `as:` |
| `accept: {after: "100 ms"}` | `accept after 100 [ms] { @SyscribeStep { 'after' = '100 ms'; } }` | `after: "100 ms"` |
| `accept: {when: "island > 0"}` | `accept when island > 0 { @SyscribeStep { 'when' = 'island > 0'; } }` | `when: "island > 0"` |
| `effect: {send: GridSample, via: out, payload: {v: "m.v"}}` | `do send new GridSample(v = m.v) via 'out'` | the same map, from any `send new T(k = e) [via p]` |
| `assign: "island := 1"` alone | `do assign island := 1 { @SyscribeStep { 'assign' = 'island := 1'; } }` | `assign:` from the annotation |
| a send `effect:` with `assign: "vSet := m.v; island := 0"` | `do action { send new …; then assign vSet := m.v; then assign island := 0; }` | the send as `effect:`, `assign:` from the annotation |
| `internal: true` | `then <its own source> { @SyscribeStep { internal = 'true'; } }` | `internal: true`, no `target:` |
| `entryAction: {send: Shutdown, via: gridCtl}` (also `doAction`, `exitAction`) | `entry send new Shutdown() via gridCtl;` | the same map |
| `guard: "(v0 - s.v) * (230 SI::V) >= iInj * (0.1 SI::ohm)"` | `if (v0 - s.v) * (230 [SI::V]) >= iInj * (0.1 [SI::ohm])` and `guard = '…'` in the annotation | the authored guard |
| `guard: "s.v > {{Features::GridProfile.overVoltagePu}}"` | `if s.v > Features::GridProfile.overVoltagePu` and `guard = '…'` in the annotation | the authored guard, placeholder included |
| `accept: {after: "{{Features::GridProfile.clearingMs}} ms"}` | `accept after Features::GridProfile.clearingMs [ms] { @SyscribeStep { 'after' = '…'; } }` | the authored `after:` |

The annotation follows the transition's `then <target>`:

```sysml
state Measure {
    accept s : Probe via samples if (v0 - s.v) * (230 [SI::V]) >= iInj * (0.1 [SI::ohm]) do assign iInj := 0 [SI::A] then Idle {
        @SyscribeStep {
            guard = '(v0 - s.v) * (230 SI::V) >= iInj * (0.1 SI::ohm)';
            'assign' = 'iInj := 0 SI::A';
        }
    }
}
```

**Order.** The machine runs a transition's effect and then its assignments, in the order written. The
`do action` body says the same with `then` successions, so a SysML v2 tool reads the same order.

**Internal transitions.** SysML v2 has no internal transition. The export writes one as a transition
back to its own source, marked `internal = 'true'`. Syscribe reads it back as internal. Another SysML v2
tool sees a self-transition, which also runs the state's exit and entry actions and restarts its timers.

**Units.** In the format a unit follows its number (`230 SI::V`); SysML v2 brackets it (`230 [SI::V]`).
The export brackets every such unit. A guard whose spelling changed this way keeps its authored text in
the annotation; a send argument is read back with the bracket removed. A guard that needs no change is
written natively and reads back in the parser's operator spelling (`and` as `&&`), an equal expression
(§26).

**SysML from elsewhere.** Ingestion reads `accept s : T`, `send new T(k = e) via p` and `entry send …`
in any `.sysml` file. A machine that sends this way becomes executable, so `validate` also applies the
executable-machine checks to it. `assign:`, `after:`, `when:` and `internal:` come only from the
annotation. Without it, a `do assign x := 1` keeps its display-only `effect: {name: "x := 1"}` and a time
trigger its `accept: {payload: "after 5 [s]"}`. A `.sysml` machine declares no `variables:`, so an
`assign:` there would raise `E884`.

**Feature parameters.** A placeholder `{{Features::GridProfile.clearingMs}}` in a guard or `after:` is
bound per Configuration. The export writes it as the feature reference it names,
`Features::GridProfile.clearingMs`: the qualified name of the `FeatureDef`, then the parameter by feature
chaining (`.`), which the parser reads as a feature-chain expression. A unit after it is bracketed like a
unit after a number (`Features::GridProfile.clearingMs [ms]`). The authored text, placeholder included,
is the annotation's `guard`/`'after'`, so ingestion reads the transition back exactly. `export-sysml`
does not write the feature model (a `FeatureDef` or `FeatureModel` is `// skipped:`), so another SysML v2
tool sees `Features::GridProfile` as an unresolved name.

**What still degrades.** A send with a `to:` or positional arguments, an effect action beside `assign:`,
an effect map with its own `assign:`, a `done:` trigger, or anything that does not read back identically
stays a comment.

### Variables and the initial effect — `REQ-TRS-SYSMLV2-115`

An executable machine's `variables:` are attribute usages of the state def, and an executable action's
(an `ActionDef` or `Action`, GH #582) attribute usages of the action def or action before its steps, in
the order declared, each marked as a variable by `@SyscribeStep { variable = 'true'; }`:

| Native field | SysML v2 text |
|---|---|
| `{name: vRef, value: "600"}` | `attribute vRef = 600 { @SyscribeStep { variable = 'true'; } }` |
| `{name: dv, value: "0 SI::V"}` | `attribute dv = 0 [SI::V] { … }` |
| `{name: n, value: "0", typedBy: ScalarValues::Integer}` | `attribute n : ScalarValues::Integer = 0 { … }` |
| `{name: iInj, value: "0", unit: A}` | `attribute iInj = 0 [A] { @SyscribeStep { variable = 'true'; value = '0'; unit = 'A'; } }` |

The value is written in SysML v2 spelling (a unit bracketed, a placeholder as its feature reference). A
`typedBy:` is written as the attribute's type; a variable without one has no type in the export either.
The annotation carries `unit` when the variable has one, and the authored `value` whenever the native
value would not read back as written. Ingestion reads a marked attribute as a `variables:` entry
`{name, value, typedBy?, unit?}` and not as a child `Attribute`. An attribute without the marker, as in
SysML from another tool, stays the state def's or action def's child `Attribute`: a value there is not
known to be the machine's or action's data. A directed attribute in an action body (`in attribute p :
Real;`) stays one of the action's `parameters:`, marker or not.

```sysml
action def ReportFault {
    attribute retries = 0 {
        @SyscribeStep {
            variable = 'true';
        }
    }
    send logFault : Interfaces::EventLog::record { … }
    …
}
```

SysML v2 gives the initial transition no effect: its grammar (`EntryTransitionMember`) allows only `then
S;` or `if g then S;`, and the 0.62 parser reads only `then S;`, which has no body. `initialEffect:`
therefore travels as JSON in `@SyscribeStep { initialEffect = '…'; }` in the state def's body, right after
the initial `then S;`:

```sysml
state def Counter {
    attribute n : ScalarValues::Integer = 0 {
        @SyscribeStep {
            variable = 'true';
        }
    }
    state Idle;
    then Idle;
    @SyscribeStep {
        initialEffect = '{"assign":"n := 1","send":"Hello","via":"out"}';
    }
}
```

A variable or an initial effect that would not read back identically (an unknown key on a variable, an
`initialEffect:` that is not a map) is reported as `// dropped: variables[<name>] on <qname>` or
`// dropped: initialEffect on <qname>`, never dropped silently, on a state def or an action alike. A
case has no `variables:`; any there are reported as `// dropped: variables on <qname>`.

## 42. Attribute multiplicities, attribute bodies, enumerations and string literals — `REQ-TRS-SYSMLV2-116`, `REQ-TRS-SYSMLV2-117` (GH #602)

Before GH #602 the reader lost some members with no finding. Each is now read, or counted in `W543`:

| SysML v2 | Read as |
|---|---|
| `attribute ports : Integer[1..4];`, `enum modes [0..2] : Mode;` | `multiplicity: "1..4"` / `"0..2"` |
| `attribute codes : Integer[2] ordered nonunique;` (also `part`, `port`, a keyword-less feature) | `isOrdered: true`, `isNonunique: true` |
| `attribute mode : Mode = Mode::off;`, `= a.b`, `= n * 2`, `= ("a", "b")` | `value:` as the expression text |
| `attribute r = n;` (a bare name: the export would write it back as a string) | counted as `value expression` |
| `attribute x := 0;`, `default = 0`, `default := 0` | `valueKind: initial` / `default-bound` / `default-initial` |
| the usages in an `attribute def`, `attribute`, `item` or `enum` usage body | that element's children (as an `item def`'s); `connect`, `bind`, `succession`, KerML members, … counted under their own kinds |
| `enum def L { low = 0.25 [SI::m]; }` | `values: [{name: low, value: 0.25, unit: SI::m}]` |
| `doc` and `@T { … }` in an `enum def` body | the enumeration's doc and `metadata:` |
| `#T on = 1;`, `enum standby { @T { k = "v"; } }` | the literal's `metadata:` (types resolved like an element's) |
| a literal's typing, multiplicity, subsetting, redefinition, short name, doc or other body member | counted as `enumeration literal member` |

A string literal is read with every KerML escape decoded (`\"`, `\'`, `\\`, `\n`, `\t`, `\r`, `\b`,
`\f`); the parser itself decodes only `\"`.

`sysml-v2-parser` 0.62.0 drops the multiplicity of `enum e : T [0..2];` (after the typing) with no
diagnostic. `export-sysml` therefore writes an `Enumeration`'s multiplicity before its typing
(`enum e [0..2] : T;`), which the parser reads.

On export (`REQ-TRS-SYSMLV2-117`), a string `value:` is written unquoted, as an expression, only when it
parses as one *and* every bare name in it is a name in the model: the last segment of an element's
qualified name or the `name:` of an inline feature, enumeration literal, parameter, variable or other
frontmatter list entry. A name inside a qualified name (`Mode::off`), a called function, a unit in
`[…]` or an expression keyword is not checked. So `n * 2` next to a feature `n` stays an expression,
and `Cdd_Gateway.h` and `include/Cdd_Gateway.h`, which parse as a feature chain and a division but name
nothing, are written `"Cdd_Gateway.h"` and `"include/Cdd_Gateway.h"`. Every string literal escapes `\`,
`"`, newline, tab, carriage return, backspace and form feed, and the reader decodes them back. An
enumeration literal's `metadata:` is written as annotations in the literal's body
(`enum on = 1 { @Tag { note = "x"; } }`) instead of a `// dropped:` line. The `@Syscribe…` annotations
keep their single-quoted values (`@SyscribeStep { variable = 'true'; }`).
