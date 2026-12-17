# Foreign-Format Plugins (stdio)

`GUIDE · STDIO-PLUGINS`

Other teams and tools already express systems models in other text-based notations — a project's
own domain-specific language, a legacy format, anything not SysMLv2. **stdio-subprocess plugins**
let a directory inside the model tree be authored in one of those notations, parsed by an external
process Syscribe spawns and talks to over stdio, and merged into Syscribe's graph as first-class
elements — so a native `Requirement`/`Allocation`/`derivedFrom:`/`satisfies:`/`verifies:` can
reference them exactly as it would a hand-authored Markdown element (`ADR-SYS-PLUGIN-002`).

Everything here is **opt-in**: a model with no `[plugins]` table behaves exactly as before, and
none of this runs.

This is **read-only ingestion**. The foreign folder stays authoritative and is edited by its own
native tooling — Syscribe never writes into it.

---

## 1. Marking a package foreign — `foreignFormat:`

<!-- syscribe-example: config="toydsl-plugin.toml" -->
```yaml
---
type: Package
name: Legacy
foreignFormat: toydsl
---
```

Only the `_index.md` itself stays a native element (name, doc body, containment tree entry); every
other file under that directory is excluded from native parsing and supplied instead by the plugin.

> This page also covers **results plugins**, which convert a test report instead of a package: see
> [section 10](#10-results-plugins-kind-results). A plugin's `kind` says which it is.

## 2. Declaring the plugin — `[plugins.<alias>]`

```toml
[plugins.toydsl]
command = "python3"                 # PATH-resolved name, or a path relative to the model root
args = ["plugins/toydsl_plugin.py"] # optional, default []
timeout_ms = 10000                  # optional, default 10000
kind = "foreign"                    # optional: "foreign" (the default), "results" (section 10)
                                    # or "generator" (generators.md)
```

The same table also declares the reverse direction, a **generator** (`kind = "generator"`) that writes
files from the model: see [Generators](generators.md).

The table key is the alias `foreignFormat:` refers to. Plugin execution happens inside the normal
model walk — every command that loads the model (`validate`, `show`, the web server, MCP, the LSP)
runs configured plugins automatically, with no extra step.

## 3. The wire protocol

Syscribe spawns `command` (with `args`, working directory the model root), writes one JSON request
object to its stdin, then closes stdin:

```json
{
  "protocolVersion": 1,
  "alias": "toydsl",
  "packageQname": "Legacy",
  "packageDir": "/abs/path/to/model/Legacy",
  "modelRoot": "/abs/path/to/model"
}
```

The plugin reads whatever files it needs under `packageDir` itself — ordinary filesystem access, no
host-function RPC layer to go through — and writes exactly **one** JSON object to stdout, then
exits `0`:

```json
{
  "elements": [
    { "qname": "PressureSensor", "type": "PartDef", "name": "PressureSensor", "doc": "Measures cabin pressure." },
    { "qname": "SamplingRate", "type": "RequirementDef", "id": "REQ-TOY-001", "doc": "..." }
  ],
  "diagnostics": []
}
```

- `qname` is joined onto the owning package's qualified name (`Legacy::PressureSensor` above).
- `type` must name a recognised element type ([the same inventory](../format/index.md) native `.md`
  files use); an unrecognised value drops that one element with `W553` rather than failing the run.
- Any extra keys (`id`, `name`, `custom_fields`, …) flow straight into the element's frontmatter,
  exactly like hand-authored YAML.
- A `type: Requirement` element with a valid `REQ-*` id opts into the *full* native Requirement
  traceability rule set (breakdown-ADR, leaf-assignment, …), the same as a hand-authored one.
- `diagnostics` is the plugin's own opinion about its source (parse errors, ambiguous constructs);
  it's folded into a single `W551` finding rather than becoming per-plugin dynamic error codes.

**Plugin logging must go to stderr.** stdout is reserved for exactly one envelope object — no
NDJSON, no trailing debug prints mixed in.

## 4. Linking to (and from) the native model

A plugin-emitted element is a real `RawElement`, so it carries the same cross-reference fields a
hand-authored one does — `satisfies:`, `derivedFrom:`, `allocatedTo:`, `typedBy:`, `supertype:`,
`verifies:`, etc. — resolved by Syscribe's normal resolver, by qname or stable id, after the merge.
There is no special syntax and no pre-validation step the plugin needs to perform itself:

```json
{ "qname": "FlowController", "type": "Part", "domain": "software", "satisfies": ["REQ-TOY-100"] }
```

This links **out of** the foreign subtree into the native model — the plugin just needs to know the
target's id or qname, the same way a hand-authored `.md` file would.

Linking **into** the foreign subtree from the native model works too, with one caveat: `verifies:`
targets are checked against a fixed legality rule (`E104`) — a native `Requirement`, or a
requirement/architecture-shaped element (`Part`/`PartDef`/`Attribute`/`Port`/`Connection`/
`Interface`/`Item`/`Allocation`/`RequirementDef`, defs or usages) that was *actually synthesized* by
this mechanism, not merely of a matching kind. A native `TestCase` can `verifies:` a plugin-emitted
`PartDef` for exactly this reason; it cannot `verifies:` an ordinary hand-authored `PartDef` sitting
outside any `foreignFormat:` package — `E104` still rejects that, unchanged. Every other
cross-reference kind (`satisfies:`, `derivedFrom:`, `allocatedTo:`, …) has no such gate in either
direction.

### Suspect links

A plugin-emitted element's links (including `implementedBy: path#symbol` entries) can be baselined
like any other (`ADR-SYS-SUSLINK-001`). It has no file of its own, so `suspect accept <element>
<target>`, `--all` and `--all-unbaselined` store the baseline on the anchor `_index.md`, under its
qualified name (GH #573, `REQ-TRS-SUS-LINKS-009`):

```yaml
elementBaselines:
  "Interfaces::com::example::car::media::MediaItem":
    Interfaces/com/example/car/media/MediaItem.aidl#MediaItem: "blake3:…"
```

`validate` reports a later change as `W090` on the anchor, and `suspect list` reads the same map.
An entry for a qualified name the plugin no longer emits is `W097`. A baseline an earlier release
wrote into the anchor's own `traceBaselines:` is not read for the element (its link shows as
unbaselined): accept the link again and delete that key.

The link provenance of a plugin-emitted element (`linkProvenance:`, how a link was asserted and who
reviewed it) lives on the same anchor, under `elementLinkProvenance:` keyed by the element's
qualified name (GH #575); `link-review record`/`accept`/`ingest` write there. A plugin may emit
`linkProvenance:` on an element (for example `method: imported`), and it is read for a target the
anchor has no entry for, but a `reviewedBy:` in plugin output does not count (`W331`): a review is
a person's, recorded with `link-review accept`.

## 5. Trust model

A plugin is a plain OS subprocess with **full access** — filesystem, network, everything the
Syscribe process itself can do. There is no sandbox: configuring `[plugins.<alias>].command` means
trusting that command, the same trust level this codebase already accepts for `[plantuml] jar`/
`plantuml` on `PATH` and the `[remote]` `sh -c` download hook. Only configure a plugin command you
trust, the same way you'd trust any other dev-tool dependency on `PATH`.

- **No `memory_max_bytes`.** Enforcing a memory ceiling on a plain subprocess needs `setrlimit`/
  cgroups/platform-specific work, out of scope here.
- **`timeout_ms` (wall-clock) is the only enforced safety net.** A runaway plugin is killed, not
  memory-bounded. A plugin that deliberately forks a surviving orphan process can, in principle,
  outlive its own kill — a known, accepted limitation of the no-sandbox trade-off, not something
  this mechanism defends against.

(A sandboxed WASM-based alternative was designed separately, `ADR-SYS-PLUGIN-001`, trading this
simplicity for a real filesystem/network sandbox at the cost of a compile-to-WASM toolchain
requirement on every plugin author. It was never shipped; this stdio mechanism is what's built.)

## 6. Validation

| Code | Condition |
|---|---|
| `E108` | Two elements — any origin — share a qualified name (origin-agnostic sibling of `E101`) |
| `E550` | `[plugins.<alias>].command` cannot be resolved — not found on `PATH`, or not executable |
| `E551` | `foreignFormat: <alias>` has no matching `[plugins.<alias>]` entry |
| `W550` | Plugin execution failed (spawn error, non-zero exit, timeout) — that package contributes zero elements this run |
| `W551` | Plugin returned malformed JSON, or reported its own parse diagnostics |
| `W552` | One element's extra frontmatter didn't map cleanly — that element dropped, siblings kept |
| `W553` | One element's `type:` isn't recognised — that element dropped |

A plugin failure never aborts the rest of `validate` — it downgrades only that package's
contribution, the same graceful-degradation posture multi-repo composition's `RefState::Unknown`
already established. Gate CI on any of these with `validate --deny W550`, etc.

## 7. Debugging a plugin

```bash
syscribe -m model/ plugins run toydsl --dry-run
```

Invokes one configured plugin and prints its raw envelope JSON without merging it into the graph or
running validation — the fastest loop for a plugin author, including seeing exactly what came back
when it doesn't parse.

## 8. Authoring a plugin

See [`examples/stdio-plugins/toy-python/`](https://github.com/sjames/syscribe/tree/main/examples/stdio-plugins/toy-python)
for a complete, dependency-free example: a stdlib-only Python script recognising a tiny made-up DSL.
No build step, no toolchain — any language capable of reading stdin and writing stdout works.
For a realistic one, see the AIDL interface importer in section 11.

## 10. Results plugins (`kind = "results"`)

A results plugin converts a test report — a rig log, TAP, a vendor's HIL export — into the normalised result
records of `ingest-results --format records`, so system and integration results join the traceability graph
without a change to Syscribe (`REQ-TRS-RESPLUG-001`).

```toml
[plugins.rig]
command = "python3"
args = ["../rig_plugin.py"]
kind = "results"          # without it, `--format plugin:rig` is refused (E552)
timeout_ms = 10000
```

```bash
syscribe -m model/ ingest-results --format plugin:rig --environment TE-HIL-01 rig.log
syscribe -m model/ plugins run rig --report rig.log --dry-run      # the raw envelope, nothing merged
```

**Protocol.** Syscribe writes one JSON request to the plugin's stdin and closes it, then reads one JSON object
from stdout:

```json
{"protocolVersion": 1, "alias": "rig", "reportPath": "/abs/rig.log", "modelRoot": "/abs/model",
 "run": "r7", "config": "CONF-X", "environment": "TE-HIL-01"}
{"records": [{"testCase": "RIG:BRK-1", "scenario": "…", "verdict": "pass"}], "diagnostics": ["converted 3 cases"]}
```

`run`, `config` and `environment` are sent only when given on the command line. `diagnostics` are strings (or
objects with a `message`) and are shown to the user. The envelope must be one object whose `records` is an
array; unknown top-level fields are rejected so a typo is not silently ignored.

**Same validator.** What comes back goes through exactly the record validator, the join (id, qualified name,
`extRef`) and the environment resolution of the built-in format, so a plugin cannot store anything the
built-in format could not. Hashes it supplies are discarded. A waived record without a rationale, an unknown
verdict, an unknown environment, a measurement that violates its own limit: each rejects the whole ingest.

**Failure.** A missing entry, an unreadable report, a command that is not found, cannot start, times out,
exits non-zero (its stderr tail is shown), writes something that is not an envelope, or writes no records, is
`E553` naming the alias and the cause. Nothing is written. A `kind` that does not match its use is `E552`.

**Command-line values.** `--environment` and `--build-commit` fill provenance a record leaves empty. A value in
the record is kept.

**Trust.** A results plugin is a plain OS subprocess with the user's rights, exactly like a foreign-format
plugin (section 5). `timeout_ms` is the only enforced limit. It receives a path, not the model's contents.

**Authoring.** See [`examples/stdio-plugins/results-python/`](https://github.com/sjames/syscribe/tree/main/examples/stdio-plugins/results-python):
a converter for a made-up rig log and one for TAP, both standard-library Python, with sample reports.

## 9. What's not built yet

This is Phase 1 of a phased rollout (`ADR-SYS-PLUGIN-002`). Not yet built:

- **Content-hash caching.** Each `walk_model` re-invokes every configured plugin from scratch —
  fine for a fast script, potentially wasteful under `syscribe-server`'s reload-on-any-change. A
  `.syscribe/cache/plugins.json` cache (mirroring `syscribe summarize`'s convention) is deferred
  follow-on scope.
- **Write-protection for plugin-owned elements** in the web UI's/MCP's mutate routes.
- **`plugins list`** CLI verb (mirrors `repos list`).

## 11. Interface-description plugins

Software interface descriptions (AIDL, Franca IDL, AUTOSAR ARXML, C/C++ headers) are imported the
same way as any other foreign format: by a stdio plugin, with no parser in the core (GH #372,
`REQ-TRS-PLUGIN-001`). They use the same request and the same `{elements, diagnostics}` envelope as
section 3; what makes them "interface-style" is only which element types they emit and how they fill
them:

- **Namespaces.** The language's own namespace (an AIDL `package`, a Franca `package`, an ARXML
  `AR-PACKAGE`) becomes nested `Package` elements under the foreign package, one per segment, so a
  type `a.b.C` has the qualified name `<foreign package>::a::b::C`.
- **Interfaces** become `InterfaceDef` elements whose methods are [`operations:`](../format/operations.md):
  each parameter has `name`, `typedBy`, `direction` (`in`/`out`/`inout`) and, for a collection,
  `multiplicity`; a result is `returnType`; a fire-and-forget method is `isAsync: true` (and has no
  `returnType`).
- **Data types** become `ItemDef` elements with `features:` (records, structs) or `EnumerationDef`
  elements with `values:` (enumerations). A constant is a feature with `isConstant: true` and
  `value:`.
- **Type references** are written as qualified names of the elements the plugin itself emits,
  resolved through the source's imports, or as `ScalarValues::*` for primitives. A name that cannot be
  mapped is left out of `typedBy` and reported as a diagnostic; one that maps but is not declared is
  kept, so Syscribe reports it as `W404`.
- **Trace.** Every declaration carries `implementedBy: <path relative to the model root>#<Name>`,
  so `W023` checks the file exists and, with a `[matchers]` pattern for the extension, `W089` checks
  the declaration is still in it (both on `InterfaceDef`, as for any element). Symbol drift works
  too: `suspect accept <element> <path>#<Name>` (or `--all-unbaselined`) stores the baseline on the
  anchor `_index.md`, under `elementBaselines:` keyed by the element's qualified name, and `W090`
  reports a later change to the declaration (see *Suspect links* below).
- **Diagnostics** name the file and line (`"message": "Interfaces/a/IFoo.aidl:3: unknown annotation
  @Frobnicate ignored"`, plus `source_ref`), and the plugin keeps every declaration it could read.
- **Re-runnable.** The same files give the same envelope: files in sorted order, declarations in file
  order, qualified names derived from the source alone. A re-import after an upstream change is an
  ordinary model diff for review.

### AIDL (`examples/stdio-plugins/aidl/`)

The reference plugin is [`aidl_plugin.py`](https://github.com/sjames/syscribe/tree/main/examples/stdio-plugins/aidl),
standard-library Python 3:

```toml
[plugins.aidl]
command = "python3"
args = ["../aidl_plugin.py"]

[matchers]   # optional: lets W089 judge `<file>.aidl#<Name>`
aidl = ['(?m)^\s*(?:@\w+(?:\([^)]*\))?\s+)*(?:oneway\s+)?(?:interface|parcelable|enum|union)\s+([A-Za-z_]\w*)']
```

| AIDL | Syscribe |
|---|---|
| `package a.b.c;` | `Package` `a`, `a::b`, `a::b::c` under the foreign package |
| `import a.b.T;` | references to `T` resolve to `<foreign package>::a::b::T` |
| `interface I { ... }` | `InterfaceDef I` with `operations:` |
| method `R m(...)` | operation `m`; `returnType: <R>`, none for `void` |
| parameter `in`/`out`/`inout T p` | `{name: p, typedBy: <T>, direction: in/out/inout}`; no direction written is `in` |
| `oneway` on the interface or the method | `isAsync: true` (every method, or that one) |
| `const T N = v;` (interface or parcelable) | feature `{name: N, typedBy: <T>, isConstant: true, value: v}` |
| `parcelable P { T f [= v]; }` | `ItemDef P` with feature `{name: f, typedBy: <T>, default: v}` |
| `parcelable P;` / `parcelable P cpp_header "..";` (unstructured) | `ItemDef P` with no features |
| `union U { ... }` | `ItemDef U`, every field multiplicity `0..1` |
| `enum E { A = 1, B }` | `EnumerationDef E` with `values: [{name: A, value: "1"}, {name: B, value: "2"}]` |
| nested declaration `Outer.Inner` | element `Outer::Inner` |
| `int`, `long`, `byte` | `ScalarValues::Integer` |
| `float`, `double` | `ScalarValues::Real` |
| `boolean` | `ScalarValues::Boolean` |
| `String`, `CharSequence`, `char` | `ScalarValues::String` |
| `T[]`, `List<T>` | `typedBy: <T>`, `multiplicity: "0..*"` |
| `@FixedSize ... T[N]` | `multiplicity: "N"` |
| `@nullable T` (single value) | `multiplicity: "0..1"`; on an array or list it stays `0..*` |
| `List<T>` / `T[]` / `@nullable` result | `returnType: <T>`, noted in the operation `doc` (an operation has no return multiplicity) |
| `/** doc */` | `doc` of the element, operation, feature or literal |
| codegen-only annotations (`@utf8InCpp`, `@Backing`, `@JavaDerive`, `@VintfStability`, ...) | accepted, no model meaning |
| any other annotation | diagnostic, ignored |
| `Map<K,V>`, `IBinder`, `ParcelFileDescriptor`, `FileDescriptor`, type parameters | diagnostic; `typedBy` left out |
| transaction ids (`m() = 3;`) | ignored |

An emitted `InterfaceDef`, as the merged frontmatter reads (abridged):

<!-- syscribe-example: skip reason="emitted by the AIDL plugin inside a foreignFormat package; its typedBy targets exist only in that imported tree" -->
```yaml
type: InterfaceDef
name: IMediaService
implementedBy: Interfaces/com/example/car/media/IMediaService.aidl#IMediaService
features:
  - {name: MAX_QUEUE_LENGTH, typedBy: ScalarValues::Integer, isConstant: true, value: 500}
operations:
  - name: readQueuePage
    parameters:
      - {name: offset, typedBy: ScalarValues::Integer, direction: in}
      - {name: items, typedBy: Interfaces::com::example::car::media::MediaItem, direction: out, multiplicity: "0..*"}
    returnType: ScalarValues::Integer
  - name: seekTo
    isAsync: true
    parameters:
      - {name: positionMs, typedBy: ScalarValues::Integer, direction: in}
```

Not handled: generic parcelables' type parameters, `Map`, platform types (`IBinder`, file
descriptors), the nullability of a result, `@JavaPassthrough` and other code-generator directives,
and constant expressions beyond a single literal (kept as text in `value:`).

### Other interface formats

| Format | Interface | Method / event | Data types | Status |
|---|---|---|---|---|
| AIDL (`.aidl`) | `InterfaceDef` | operation (`oneway` → `isAsync`) | `ItemDef`, `EnumerationDef` | reference plugin, `examples/stdio-plugins/aidl/` |
| Franca IDL (`.fidl`) | `InterfaceDef` | operation; `broadcast` → `isAsync` operation | `struct` → `ItemDef`, `enumeration` → `EnumerationDef` | not provided; same envelope |
| AUTOSAR ARXML | port interface → `InterfaceDef`, port → `PortDef`, SWC → `PartDef` | client-server operation, runnable | data types → `ItemDef`/`AttributeDef` | not provided; same envelope |
| C/C++ headers | `InterfaceDef` per header or class | function declaration → operation | `struct` → `ItemDef`, `enum` → `EnumerationDef` | not provided; same envelope |
