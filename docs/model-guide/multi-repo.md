# Multi-Repository Composition

`GUIDE · MULTI-REPO`

Large programs partition a system model across organizational boundaries — a prime integrator assembles subcontractor models, each maintained in a separate repository. **Multi-repository composition** lets one Syscribe model import namespaces from peer repos and resolve cross-repo cross-references at analysis time, without physically merging them (§14).

Everything here is **opt-in**: a model with no `[repos]` table behaves exactly as a single repository, and none of these rules, commands, or git probes run.

The capability has three layers:

1. **Declaration** — which peer repos exist (`[repos]` in `.syscribe.toml`).
2. **Import** — which of their namespaces to mount (`repoImports:` on a package).
3. **Resolution & gating** — cross-repo references resolve, and reproducibility is enforced (`E510`–`E515`, `W510`–`W512`).

---

## 1. Declaring peer repos — `[repos]`

Peer repositories are declared in the model-root `.syscribe.toml`:

```toml
[repos]
avionics = { path = "../avionics-model", root = "model/" }
brakes   = { path = "../brakes-subsystem", root = "model/", ref = "v2.1.0" }
shared   = { path = "../shared-library", root = "model/", ref = "main" }
```

Each **table key is the repo alias** used in import declarations. Fields:

| Key | Required | Description |
|---|---|---|
| `path` | **yes** | Filesystem path to the repo root, relative to this model's `.syscribe.toml`. |
| `root` | no (default `model/`) | Where the Syscribe model lives inside the repo. |
| `ref` | no | Git tag/branch/SHA the composition is pinned to. Absent ⇒ "use whatever is on disk" (raises `W510`). |

At load time the tool resolves `<config-dir>/<path>/<root>`, walks that peer model, and indexes its element qualified names and exported stable IDs. A peer is loaded **read-only**.

---

## 2. Mounting a namespace — `repoImports:`

A package `_index.md` mounts a sub-tree from a peer repo:

```yaml
---
type: Package
name: Integration
repoImports:
  - repo: brakes        # alias from [repos]            (else E513)
    qname: BrakeSystem  # element/package in that repo  (else E514)
    as: Brakes          # local mount name (defaults to last qname segment)
---
```

This mounts the peer's `BrakeSystem` at `Integration::Brakes`. A reference written through the mount — `<package>::<as>::X` — denotes the peer's `<qname>::X` (`Integration::Brakes::REQ-BRK-001` → the peer's `BrakeSystem::REQ-BRK-001`) for every cross-reference field that resolves across repos: `verifies:`, `derivedFrom:`, `satisfies:`, `allocatedTo:`, `supertype:`, `typedBy:` (incl. inline `features:`), `subsets:`, `redefines:` — and, for hierarchical product lines (§7), `subConfigurations:` entries and the `<FeatureDef>` part of cross-tier `parameterBindings:` keys. The peer-native qualified name and the global stable id keep working. A mount on the model-root package is just `<as>`; when two mounts nest, the longer (more specific) one applies. A mounted reference that names nothing in that peer is `E512`.

```yaml
# Integration/TC-INT-002.md — all three forms reach the same peer requirement
verifies:
  - Integration::Brakes::REQ-BRK-001   # through the mount point
  - BrakeSystem::REQ-BRK-001           # peer-native qualified name
  - REQ-BRK-001                        # global stable id
```

| Field | Required | Description |
|---|---|---|
| `repo` | **yes** | Alias matching a key in `[repos]`. |
| `qname` | **yes** | Qualified name of the element/package to import, relative to the peer model root (or its unique trailing `::`-segments). |
| `as` | no | Local alias; defaults to the last segment of `qname`. |

---

## 3. Cross-repo resolution

Trace references — `verifies:`, `derivedFrom:`, `satisfies:`, `allocatedTo:` — and the structural `supertype:`/`typedBy:`/`subsets:`/`redefines:` resolve by searching **the local model first, then each loaded repo in declaration order**. A reference resolves by:

- **global stable ID** (`REQ-*`, `TC-*`, …) — the stable-ID namespace is **global** across the whole composition, so `verifies: REQ-PEER-001` finds the peer's requirement with no mount prefix; or
- **qualified name** (exact, or the trailing `::`-segment of a peer qname); or
- **mount path** — `<package>::<as>::X`, the peer's `<qname>::X` (§2).

```yaml
# local TestCase verifying a requirement owned by the avionics repo
id: TC-INT-001
type: TestCase
name: "Integrated navigation fix accuracy"
status: draft
testLevel: L4
verifies:
  - REQ-AVI-NAV-014      # resolves in the avionics peer — clean, no E512
```

Cross-repo `supertype:`/`typedBy:` links are permitted for structural reuse (e.g. a shared `PartDef`). **Integrity-level propagation does not cross repo boundaries** — each repo authors its own safety case independently.

### What the composing model sees of a peer

A cross-repo reference names a real peer element, not just a name that exists (`ADR-SYS-REPO-001`). The composing model checks it as it would a local one:

- **Connections across a mount.** In `connections:`, `sensing.command` is checked against the ports of the peer type `sensing` is typed by, including the ports that type inherits inside the peer. A port that does not exist there is `W056`; a part that does not exist locally is `E127`.
- **Typed checks.** A local TestCase that `verifies:` a peer `PartDef` is `E104`; a software part that `satisfies:` a peer hardware requirement is `E313`; a `satisfies:` naming a peer requirement that has derived children in the peer is `E312`. The same holds for `E105`, `E129`, `E311`/`W303`, `E315`, `E316` and `E634`. A deployment package `allocatedTo:` a peer `domain: hardware` part satisfies `E314`, and a peer ADR is a valid `breakdownAdr:`.
- **Integrity levels.** A local element satisfying or deriving from a peer requirement that declares `silLevel`/`asilLevel` must declare one too (`E842`/`E843`), and a lower one needs `breakdownAdr:` (`W808`). Levels are compared, never propagated.
- **Item references.** `REQ-SEN-001#report-temp` resolves against the peer requirement's own anchors: `check-ref` prints the item, and a local body citing a missing one is `W092`.
- **Read-only.** Findings only ever name your files. A defect inside the peer is the peer's own `validate`'s business, and no write command touches a peer file.
- **Not coverage, unless asked.** A local TestCase verifying a peer requirement does not make it count as verified in `W002`/`W305`, nor by default in `requirement-coverage`, `coverage` or `matrix`. With `--repos` those three reports add every peer requirement a local element references (`verifies:`, `satisfies:`, `derivedFrom:`, `refines:`, or a `links:` type extending one), tagged `[repo <alias>]` / `"repo"`, and grade it as a local requirement on local evidence only — local TestCases, local satisfiers, local derived children (GH #543).
- **Write unambiguous references.** A trailing-segment reference (`verifies: [Item]`) names a peer element only when exactly one peer element ends with it. Otherwise it is accepted but not checked, and raises `W514` listing the candidates. Prefer a mount path, the peer-native qualified name or a stable id.

The read and analysis commands show peer elements too, under their mount path (or peer-native name), tagged `[repo <alias>]`:

```bash
syscribe -m model/ check-ref Sensing::SensorUnit   # resolved, PartDef [repo sensing]
syscribe -m model/ show REQ-SEN-001                # the peer requirement, read-only
syscribe -m model/ links Products::HomeHub         # peer targets with their type
syscribe -m model/ find SensorUnit                 # includes peer matches
syscribe -m model/ list PartDef --repos            # add peer elements to a listing
syscribe -m model/ who-verifies REQ-SEN-001        # local TestCases verifying a peer requirement
syscribe -m model/ requirement-coverage --repos    # also grade the peer requirements local elements reference
syscribe -m model/ coverage --repos                # (likewise matrix --repos), on local evidence only
syscribe -m model/ n2 Products::HomeHub            # peer-typed parts on the axis
syscribe -m model/ connectivity Products::HomeHub  # edges to peer elements (leaves)
```

---

## 4. Reproducibility — git refs and submodules

`[repos]` is **complementary to git submodules**, not a replacement: a submodule provides the pinned checkout on disk, and `[repos]` adds the model-level resolution above plus two reproducibility gates on top. A peer can equally be a sibling checkout or a monorepo path.

- **`W511` — checkout drift.** When a repo has a `ref:`, validation compares the peer work tree's `HEAD` with the commit the `ref:` resolves to and warns when they differ ("your checkout has moved off the pinned ref").
- **`W512` — gitlink/ref disagreement.** When `path` is a git **submodule** of the composing model's repo, validation compares the commit the `ref:` resolves to against the **gitlink** the parent repo records (`git ls-tree HEAD <path>`) and warns when `.syscribe.toml` disagrees with `.gitmodules`.

Both are **opt-in advisories** by default and become a hard CI gate with `--deny`:

```bash
# fail CI unless every peer is at its pinned, consistent snapshot
syscribe -m model/ validate --deny W510 --deny W511 --deny W512
```

Neither is ever raised when the comparison can't be made — git unavailable, the peer is not a work tree, the `ref:` does not resolve, the path is absent, or (for `W512`) `path` is not a submodule — so they never false-flag a non-reproducible-by-design layout.

---

## 5. CLI

```bash
syscribe -m model/ repos [list]              # configured repos: path, ref, on-disk + sync status
syscribe -m model/ repos status              # whether each pinned repo is at its ref; exit 2 on drift
syscribe -m model/ repos sync [--all | <alias>]   # git fetch + checkout <ref> (submodule-aware checkout via the repo)
```

`repos status` and `repos list` read the same drift state the validator computes, so the CLI and `W511` never disagree.

---

## 6. Validation rules

| Code | Condition |
|---|---|
| `E510` | Circular repo import — a repo transitively imports back into this model. |
| `E511` | `repos.<alias>.path` is absent on disk **and** no `ref:` is configured. |
| `E512` | A cross-repo `verifies`/`derivedFrom`/`satisfies`/`allocatedTo`/`supertype`/`typedBy`/`subsets`/`redefines` reference resolves in neither the local model nor any loaded repo (reported instead of the field's own unresolved-reference code, e.g. `E102`/`E110`). |
| `E513` | `repoImports[].repo` names an alias not present in `[repos]`. |
| `E514` | `repoImports[].qname` does not resolve to any element in the named repo. |
| `E515` | Two repos export the same stable ID — the local model and a peer, or two different peers (the id namespace is global). |
| `W510` | A repo has no `ref:` — composition is not pinned to a reproducible snapshot. |
| `W511` | A peer repo's `HEAD` has drifted from its configured `ref:`. |
| `W512` | A submodule peer's `ref:` disagrees with the parent's `.gitmodules` gitlink. |
| `W514` | A cross-repo reference given by trailing `::` segments ends the qualified name of more than one peer element (lists the candidates); it still resolves but is checked against none — write a mount path, the peer qname or a stable id (GH #541) |

See the [Rule Reference](../validation/rules.md#multi-repository-composition-e510e515-w510w512-w514-14) for the canonical table, and §14 of the [Full Specification](../format/spec.md) for the normative definition.

---

## 7. Building a product line *of* product lines — `subConfigurations:`

`[repos]`/`repoImports:` above let one model *reference* elements in a peer repo. A `Configuration` can additionally *consolidate* another repo's already-configured product line into its own via `subConfigurations:` — a prime integrator assembling a vehicle line from a battery-pack line, itself assembled from a cell-chemistry line, each maintained independently. This is a distinct, opt-in capability layered on top of everything above it (§9.7/§14.7 in the spec); see the [Variability guide §5](variability.md#hierarchical-composition) for the full treatment and `examples/hple-multitier/` for a worked example.

A `subConfigurations:` entry and the `<FeatureDef>` part of a cross-tier `parameterBindings:` key may be written through a `repoImports:` mount path, exactly like the reference fields in §2 (GH #146):

```yaml
# pack/model/Vendor/_index.md mounts the cell repo:
#   repoImports: [{repo: cell, qname: Configurations, as: CellConfs},
#                 {repo: cell, qname: Features,       as: CellFeatures}]
type: Configuration
id: CONF-PACK-001
name: "Standard pack"
status: approved
featureModel: Features
subConfigurations: Vendor::CellConfs::CONF-CELL-001       # -> the cell repo's Configurations::CONF-CELL-001
parameterBindings:
  Vendor::CellFeatures::Cell.capacityAh: 50                # -> the cell repo's Features::Cell.capacityAh
```

A mount path that names nothing in its peer is `E516`. Each tier's keys resolve through **that tier's own** mounts, so a higher tier sees a parameter the pack tier closed through `Vendor::CellFeatures` as already bound (`E523` if it binds it again; not reported open by `W513`).

The consolidating tier may also **constrain** a lower tier's selections (`ADR-SYS-HPLE-002`): an upper `FeatureDef`'s `requires:`/`excludes:` (or a `crossTreeConstraints:` entry) may name a lower-tier `FeatureDef` by its peer qualified name, `FEAT-*` id or mount path (`Vendor::CellFeatures::Chemistry::Nmc`). It is judged against what the consolidated Configurations selected — `requires:` is met when any of them selects it (`E219` otherwise), `excludes:` violated when any does (`E220`); `feature-check --deep` reports it as `E225`. Only the consolidating repo reports it. The lower tier may publish its interface with `exports:` on its catalogue `Package` `_index.md` — the features and dotted parameters an upper tier may name; naming anything else is `E524`, a bad entry `E525`. See [Variability §5](variability.md#hierarchical-composition).
