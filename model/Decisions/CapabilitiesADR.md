---
type: ADR
id: ADR-SYS-CAPS-001
name: "Model-format capabilities and build identity: one registry of the fields, types and config keys each release added, reported by capabilities and required by a model; a -dev version on main between releases; the commit in every version string"
status: proposed
tags:
  - cli
  - config
  - contract
  - release
---

## Context

GH #629 (Syscribe 0.66.0, main at `9cf454ce`). A front end that writes PlanningItem `priority:` (#622),
`acceptance:` with `evidence[].criterion` (#624) or a feature placeholder in a `features:` entry's
`value:` (#601) cannot find out whether the installed `syscribe` reads them, and a model that uses them
cannot keep a Syscribe that does not read them from loading it.

### What exists today

| Piece | Behaviour (main, 0.66.0) |
|---|---|
| `syscribe capabilities [--json]` (`crates/syscribe/src/contract.rs`, `REQ-TRS-CAPS-001`) | `version` (`CARGO_PKG_VERSION`), every command with its options, the JSON contracts, `mcpTools`, LSP custom requests/notifications, and `features`: 16 hand-listed names (`OPTIONAL_FEATURES`), each `true` when every command or `command --flag` it needs exists. Nothing about model fields, element types or `.syscribe.toml` keys. The document itself has no published schema. The LSP `initialize` result carries the same document. |
| `--version` / `-V` / `version` (`main.rs`) | `syscribe 0.66.0` — `CARGO_PKG_VERSION` only. The MCP `serverInfo`, the LSP `serverInfo`, `export --resolved` `meta`, baselines' `tool_version` and the coverage `Basis.tool_version` use the same string. No crate has a `build.rs`; no commit is recorded anywhere in the binary. |
| `[syscribe] minVersion` (`min_version.rs`, `REQ-TRS-MINVER-001`, GH #496, since 0.62.0) | A model declares `"0.61.0"` or `">=0.61.0"`. Every command, `syscribe-server`, `mcp` and `lsp` refuse an older binary with exit `1` before reading the model. `parse_version` drops a pre-release/build suffix (`1.2.3-rc.1` = `1.2.3`). `validate` warns `W329` when an element uses an entry of the private `FEATURES` table newer than the declared minimum. |
| `FEATURES` (the `W329` table) | Eight hand-written entries: `derivedFrom:` parameters and `buildVar:` (0.61.0), `amendments:` (0.59.0), and five marked **0.67.0**: `linkProvenance:`, `elementLinkProvenance:`, `elementBaselines:`, `references:`/`crosses:`, `loopKind: loop`. |
| Versions | All four crates are `0.66.0`. A release is one commit (`release: 0.66.0 — …`) that bumps the four `Cargo.toml`, `Cargo.lock` and `docs/releases/index.md`, then a `v0.66.0` tag; `.github/workflows/release.yml` builds on the tag. Nothing bumps the version afterwards, and no check compares tag and `Cargo.toml`. |
| Distribution | Release binaries from the tag (7 targets), `cargo install --git … --locked`, `cargo install --path`, and `install.sh`. Not published to crates.io. |
| Field documentation gate | `crates/syscribe-model/tests/spec_field_coverage.rs` reads the field names of `RawFrontmatter`/`ColdFrontmatter{,2,3}` from `element.rs` and fails when one is not in the spec and `syscribe spec fields`. It is the precedent for a field-level definition-of-done test. |

### The defects

1. **Main and the release are indistinguishable.** Both say `syscribe 0.66.0`; `minVersion = "0.66.0"`
   accepts both, and the release ignores (or `W047`s) what main added.
2. **The `W329` advice is self-defeating on main.** `W329` tells a model that uses
   `linkProvenance:` to raise `minVersion` to `0.67.0`; main itself is `0.66.0`, so it then refuses
   the model (`this model requires syscribe 0.67.0 but this is syscribe 0.66.0`, exit 1, reproduced on
   main with an empty model).
3. **Model-format additions are undiscoverable.** `capabilities` names commands, not fields. A front end
   greps `syscribe template PlanningItem` for `priority:`.
4. **A bug report cannot name the build.** No commit, no dirty flag, no release/dev marker.

### Model-format additions since v0.66.0 (`git log v0.66.0..HEAD`, 166 commits)

| Proposed capability | What it adds | GH |
|---|---|---|
| `linkProvenance` | `linkProvenance:`, `elementLinkProvenance:`, `[traceability] require_reviewed_links` / `unattributed_links` | #552, #575 |
| `filelessBaselines` | `elementBaselines:` on a synthesizing package anchor | #573 |
| `usageSubsetting` | `references:` / `crosses:` on a usage | #580 |
| `unconditionalLoop` | `loopKind: loop` (older: `E117`) | #580 |
| `unitTable` | `[units]` table; inferred value types, checked bare units | #559, #562 |
| `budgetVerification` | `budgetChecks:` on a Requirement | #565 |
| `commitEvidenceRepo` | `repo:` on a commit evidence entry | #588 |
| `requirementLint` | `earsPattern:`, `lintWaivers:`, types `Term` / `Glossary` (`synonyms`, `acronym`, `avoid`, `replacedBy`, `terms`), `[reqLint]` | #586 |
| `evidenceTransfer` | `[results] transfer` | #584 |
| `claimLease` | `[agents] claim_ttl` | #485 |
| `blockedByQuestion` | `blockedBy: PI-X#Qn` | #595 |
| `usageCompleteness` | `isComplete:`, usage conformance to definitions | #599, #614 |
| `entryValuePlaceholders` | variant values and `{{…}}` feature placeholders in a `features:` entry's `value:` | #601, #625 |
| `planningPriority` | `priority:` on a PlanningItem (an enum; on `PartDef`/`Part` it stays the integer) | #622 |
| `planningAcceptance` | `acceptance:` on a PlanningItem, `evidence[].criterion` | #624 |
| `effectiveSelection` | one effective selection per Configuration (implied ancestors, mandatory members); `defaultValue:` is `W047` | #623 |

Two of these are not new keys at all: `priority:` already existed on `PartDef`/`Part`, and #601 changed
what a `value:` may contain. A gate that only diffs struct fields would miss both (open question 5).

### How other tools do it

| Tool | Mechanism | What it shows |
|---|---|---|
| Cargo `rust-version` | The oldest toolchain a package supports; an older one is an error (`--ignore-rust-version` overrides). Pre-release identifiers such as `-nightly` are ignored in the comparison. | A version floor alone, compared on the core version — the scheme `minVersion` already copies. |
| Cargo features | Named, opt-in capabilities a dependent requests by name. | Capabilities named by what they enable, not by version. |
| SemVer 2.0.0 §9–§11 | `1.0.0-alpha < 1.0.0`; build metadata (`+sha`) is ignored for precedence. | `0.67.0-dev+9cf454ce` is valid, orders before `0.67.0`, and carries the commit without changing comparisons. |
| Rust release process | Each cycle a PR bumps `src/version` on master; nightlies then report the next version (`1.N.0-nightly (<sha> <date>)`). | The development line carries the *next* version, with the commit beside it. |
| `git describe` | `v0.66.0-166-g9cf454c[-dirty]` from the nearest tag. | A build id needs git at build time; `--dirty` marks a modified tree. |
| `cargo package` | `.cargo_vcs_info.json`: `git.sha1`, `git.dirty`, `path_in_vcs`. | A source tarball can carry its commit without a `.git`. |
| `gitattributes` `export-subst` | `git archive` (GitHub's source tarballs) expands `$Format:%H$` in marked files. | A commit in a GitHub tarball with no `.git`. |
| Terraform `required_version` | A version constraint on the CLI; an unmet one prints an error and exits without acting. Modules declare their own and all must hold. | The same refusal as `minVersion`. |
| VS Code `engines.vscode` | Required `^x.y.z` in an extension manifest. | A floor, checked by the host. |
| Kubernetes API discovery | Clients list the groups/versions/resources the server serves (`kubectl api-resources`) instead of comparing server versions. | Discovery by name. |
| LSP `initialize` | Client and server exchange capability objects; a feature is used only when both sides declare it. | Negotiation by named capability; Syscribe already puts its document in `experimental.syscribe`. |

The pattern: a **version floor** for the coarse question (Cargo, Terraform, VS Code), **named
capabilities** for the precise one (Cargo features, Kubernetes, LSP), and a **pre-release + build
metadata** version so development builds sort before the release and name their commit (SemVer, Rust).

## Decision

1. **One registry of model-format capabilities.** A table in `syscribe-model` (a `capabilities` module)
   replaces the private `FEATURES` table of `min_version.rs`. Each entry has:
   - `name` — camelCase, like the existing `features` names, naming what a model author can write
     (`planningPriority`), never an issue number;
   - `since` — the first release that reads it (`"0.67.0"`);
   - `covers` — what it adds, as strings a person and a test can read: `PlanningItem.priority`,
     `*.linkProvenance`, `type:Term`, `config:[reqLint]`, `value:features[].value{{}}`;
   - `uses` — the predicate `W329` already runs per element (optional: a `[…]` config key is checked
     against `.syscribe.toml` instead);
   - `ref` — the GH issue or ADR.

   A capability is a unit an author thinks in: one per feature, possibly several keys (open question 4).
2. **`capabilities` reports it.** `capabilities --json` gains `modelFormat`: `{ <name>: { "since", "covers", "ref" } }`,
   every entry the binary knows (presence means "this build reads it"; there is no `false`). The text
   form gains a `## Model format` section. The existing `features` map keeps its meaning (commands).
   The document gets a published schema, `syscribe schema capabilities`, version `1.0`; both additions
   are optional properties, so compatible under `docs/releases/json-contract.md`. With `-m <root>`,
   `modelRequires` reports the model's `requires` list beside `modelMinVersion`.
3. **A model may require capabilities by name** (open question 2): `[syscribe] requires = ["planningPriority", …]`
   beside `minVersion`. Each name the running binary does not know is unmet. Unmet means the same refusal
   as `minVersion`: exit `1`, before the model is read, for every command, `syscribe-server`, `mcp` and
   `lsp`, with a message naming each missing capability, the running version and build, and a
   did-you-mean for a near miss. `validate`:
   - `W329` names the capability: "uses `planningPriority` (0.67.0) — raise `minVersion` to 0.67.0 or
     add it to `requires`"; it is silent for a capability listed in `requires`;
   - `W336` (new): `requires` is set while `minVersion` is absent or below the release that introduced
     `requires`, so an older Syscribe would ignore the list.
4. **Main carries the next version, as a pre-release** (open question 1). Immediately after tagging
   `vX.Y.Z`, a commit sets the four crates to `X.(Y+1).0-dev`. Every version comparison keeps ignoring
   the pre-release, like Cargo's `rust-version`: main at `0.67.0-dev` satisfies `minVersion = "0.67.0"`,
   and 0.66.0 does not. The release commit drops `-dev` (or sets a patch version). Two checks:
   `release.yml` fails when the tag is not `v<Cargo version>` or the version has a pre-release, and a
   unit test fails when a registry `since` is above the binary's core version (which today's
   `0.67.0` entries on a `0.66.0` main would have tripped).
5. **Every version string names the build** (open question 3). A `build.rs` in `syscribe-model`
   records the commit (`git rev-parse HEAD`), whether tracked files differ from it, and the commit date.
   Sources, in order: git; else `SYSCRIBE_BUILD_COMMIT` (`release.yml` sets it from `GITHUB_SHA`); else
   `.cargo_vcs_info.json`; else an `export-subst` file expanded by `git archive`; else unknown.
   - `syscribe --version`: `syscribe 0.67.0-dev+9cf454ce`, `syscribe 0.67.0-dev+9cf454ce.dirty`,
     `syscribe 0.67.0+1a2b3c4d`, or `syscribe 0.67.0` when the commit is unknown (SemVer build
     metadata; `.dirty` because a second `+` is invalid).
   - `capabilities --json` gains `build: { "commit": <40-hex|null>, "dirty": <bool|null>, "release": <bool>,
     "source": "git"|"env"|"cargo-vcs-info"|"archive"|"unknown" }`. `release` is true when the version has
     no pre-release and the tree was not dirty. `version` stays the bare Cargo version.
   - The MCP and LSP `serverInfo.version`, `export --resolved` `meta`, baseline `tool_version` and the
     coverage `Basis` record the full string. Comparisons never read the build metadata.
6. **A capability entry is part of the definition of done** (open question 5). A test in the style of
   `spec_field_coverage.rs` fails when:
   - a `RawFrontmatter`/`Cold*` field, an `ElementType` variant or a top-level `.syscribe.toml` table the
     config loader accepts is neither in a registry entry's `covers` nor in a frozen list of what
     0.66.0 already read (generated once from the v0.66.0 sources);
   - a `covers` string names a field or type that does not exist;
   - a `since` is above the binary's core version.

   What the test cannot see — a new value form of an existing key (`{{…}}` in `value:`), a new meaning
   per type (`PlanningItem.priority`), a new nested key (`evidence[].criterion`) — stays a checklist item:
   the project's discoverability checklist gains "a `modelFormat` capability, if the model can say
   something an older release ignores", and the release-notes template gains a `Capabilities:` line.
7. **Backfill** (open question 4): every addition since v0.66.0 (the Context table) and the three
   entries already in `FEATURES` before 0.67.0 (`parameterDerivedFrom` 0.61.0, `calculationBuildVar`
   0.61.0, `amendments` 0.59.0). Nothing older: a release before 0.62.0 cannot refuse a model anyway,
   and the frozen 0.66.0 list keeps the test quiet for them.
8. **Discoverability**: `help --search capability`, `help tasks` ("require a newer Syscribe"),
   `explain W329`/`W336`, the agent guide ("check `capabilities --json` `modelFormat` before writing a
   newer field; add it to `requires`"), the `.syscribe.toml` reference, `docs/releases/json-contract.md`,
   `docs/releases/index.md` (the post-release `-dev` step), spec and `prompts/spec/validation.md` +
   `docs/validation/rules.md` rows for `W336`.

### Example

```toml
# model/.syscribe.toml
[syscribe]
minVersion = "0.67.0"
requires = ["planningPriority", "planningAcceptance"]
```

```text
$ syscribe --version
syscribe 0.67.0-dev+4f0e2a91
$ syscribe -m model/ validate        # with a build of main from before #624
Error: this model requires the capability planningAcceptance, which syscribe 0.67.0-dev+9cf454ce does not have (requires in model/.syscribe.toml); upgrade syscribe
```

```json
{
  "version": "0.67.0-dev",
  "build": { "commit": "4f0e2a91…", "dirty": false, "release": false, "source": "git" },
  "modelFormat": {
    "planningPriority": { "since": "0.67.0", "covers": ["PlanningItem.priority"], "ref": "GH #622" },
    "planningAcceptance": { "since": "0.67.0", "covers": ["PlanningItem.acceptance", "PlanningItem.evidence[].criterion"], "ref": "GH #624" }
  }
}
```

## Consequences

- A front end tests `modelFormat.planningPriority` instead of grepping a template, and a model names
  what it needs instead of guessing a version. `minVersion` keeps working unchanged.
- Main and a release differ in `--version` (`-dev`, `+<sha>`), so `minVersion = "0.67.0"` refuses 0.66.0
  and accepts main; `W329`'s advice can be followed on main.
- A `-dev` build from the day after a release satisfies `minVersion = "0.67.0"` although it lacks what
  was added later in the cycle. `requires` closes that gap; the floor alone cannot.
- `requires` protects only from the release that introduces it; older binaries ignore an unknown key
  in `[syscribe]`. `W336` makes the author pair it with a `minVersion` that does refuse them.
- The release process gains one step (the post-release `-dev` commit) and two checks. If a cycle ends
  in a patch release instead of the planned minor, the `since` values of that cycle are corrected in
  the release commit; the `since`-above-version test then passes again.
- A `build.rs` that reads git makes the `syscribe-model` crate rebuild when `HEAD` moves. It watches
  only `.git/HEAD` and the ref it names, not the index, so `dirty` is as of the last rebuild, not the
  last edit; documented.
- `CARGO_PKG_VERSION` is no longer the version string a user sees; every site that prints one uses one
  function, so they cannot drift.
- Each new model field costs one registry entry; the gate catches new keys and types, the checklist the
  rest.

## Alternatives considered

- **`minVersion` only, with `-dev` on main.** Fixes defect 1 coarsely. *Not chosen alone:* a version
  cannot say which `-dev` build has `acceptance:`, and the issue reporter's front end still has no
  field to test (open question 2).
- **`requires` only, version unchanged on main.** *Rejected:* `--version` still cannot tell main from the
  release, `W329`'s 0.67.0 advice stays self-defeating, and versions before `requires` exists cannot
  be refused by it.
- **Model-format names inside the existing `features` map.** *Rejected:* `features` means "a command
  exists"; mixing in fields would give a field capability a `false` it never has and blur two
  questions a front end asks separately.
- **One capability per frontmatter field, generated from `RawFrontmatter`.** Automatic. *Rejected:*
  misses value-form and per-type changes (`PlanningItem.priority`), and yields names like `acronym`
  that say nothing about the feature.
- **`git describe` as the version** (`0.66.0-166-g9cf454c`). *Rejected:* SemVer reads `-166-g…` as a
  pre-release of 0.66.0, i.e. *older* than the release; it needs tags in the clone (shallow CI
  checkouts and `cargo install --git` may lack them).
- **Bump to `0.67.0` (no `-dev`) right after tagging.** *Rejected:* then main claims to be a release
  that does not exist, and `0.67.0` main and `0.67.0` release are indistinguishable again.
- **A capability-level "schema version" for the whole model format** (one integer). *Rejected:* every
  new field would bump it, and it says no more than `minVersion` does.

## Open questions

1. **Version on main after a release.**
   - (a) **Bump to `X.(Y+1).0-dev` in a commit right after tagging; comparisons ignore the pre-release (Cargo `rust-version` semantics).** *(recommended)*
   - (b) Leave it unchanged until the next release commit (today).
   - (c) Bump to `X.(Y+1).0-dev` and compare with full SemVer precedence, so `0.67.0-dev` does **not** satisfy `minVersion = "0.67.0"` (a model using a 0.67.0 field then needs `>=0.67.0-dev`, which `parse_version` would have to accept).
2. **Model-side requirement mechanism, and what happens when unmet.**
   - (a) `minVersion` only.
   - (b) `[syscribe] requires = [<capability>…]` only.
   - (c) **Both; an unmet `requires` is the same refusal as `minVersion` (exit 1 before the model is read, every entry point); `W329` names the capability and is silent for a listed one; new `W336` when `requires` is not backed by a `minVersion` at or above the release that introduced it.** *(recommended)*
   - (d) Both, but an unmet `requires` is a `validate` error (`E-code`) instead of a refusal, so read-only commands still run.
3. **Build identity format, and without git.**
   - (a) **`X.Y.Z[-dev]+<sha8>[.dirty]` in `--version`, MCP/LSP `serverInfo` and recorded tool versions; `capabilities --json` `build: {commit, dirty, release, source}`; sources git → `SYSCRIBE_BUILD_COMMIT` → `.cargo_vcs_info.json` → `export-subst` → none (bare version, `commit: null`).** *(recommended)*
   - (b) The same, but only in `capabilities --json` and `--version --verbose`; the plain `--version` stays bare.
   - (c) `git describe` output.
4. **Which fields get capability names, naming, backfill.**
   - (a) **One camelCase name per feature (may cover several keys, types, config tables or a value form); backfill every addition since v0.66.0 plus the pre-0.67 entries already in `FEATURES`; nothing older.** *(recommended)*
   - (b) As (a), and backfill everything since 0.62.0 (when `minVersion` appeared).
   - (c) One name per frontmatter key, generated.
5. **Capability entry as definition of done.**
   - (a) **A test that fails when a frontmatter field, element type or top-level `.syscribe.toml` table is in neither a registry entry nor the frozen 0.66.0 list, or a `covers`/`since` is wrong; value-form, per-type and nested-key changes stay a checklist item.** *(recommended)*
   - (b) Checklist only (release-notes line, discoverability checklist).
   - (c) As (a), and additionally require each GH issue closed with a `Closes` commit touching `element.rs` to touch the registry (a CI script over the commit range).

## Sources

- Cargo Book, "The rust-version field" (error on an older toolchain; `-nightly` ignored): <https://doc.rust-lang.org/cargo/reference/rust-version.html>
- Cargo Book, "Features": <https://doc.rust-lang.org/cargo/reference/features.html>
- Cargo Book, `cargo package` (`.cargo_vcs_info.json`: `git.sha1`, `git.dirty`, `path_in_vcs`): <https://doc.rust-lang.org/cargo/commands/cargo-package.html>
- Semantic Versioning 2.0.0, items 9–11 (pre-release, build metadata, precedence): <https://semver.org/#spec-item-9>
- Rust Forge, "Release process" (the `src/version` bump PR marks the fork point): <https://forge.rust-lang.org/release/process.html>
- Git, `git describe` (`--dirty`): <https://git-scm.com/docs/git-describe>
- Git, `gitattributes` `export-subst`: <https://git-scm.com/docs/gitattributes#_export_subst>
- HashiCorp, Terraform `required_version` (error, exits without acting): <https://developer.hashicorp.com/terraform/language/block/terraform#required_version>
- VS Code, Extension Manifest `engines`: <https://code.visualstudio.com/api/references/extension-manifest>
- Kubernetes, "The Kubernetes API" (API discovery): <https://kubernetes.io/docs/concepts/overview/kubernetes-api/>
- LSP 3.17, `initialize` and capabilities: <https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#initialize>
