# Release process

How a Syscribe release is cut, what version `main` carries between releases, and what every change must ship
before it counts as done (`ADR-SYS-CAPS-001`, GH #629).

## Versions

`main` carries the **next** version with a `-dev` pre-release identifier: after `v0.66.0` is tagged, `main` is
`0.67.0-dev` until `v0.67.0` is cut. A release is the same version without `-dev`.

Version comparisons ignore the pre-release and build metadata, like Cargo's `rust-version`: a build of `main` at
`0.67.0-dev` satisfies a model's `[syscribe] minVersion = "0.67.0"`, and the `0.66.0` release does not. A `-dev`
build from early in a cycle lacks what was added later in it; a model that needs one of those names it in
`[syscribe] requires` (see [Model-format capabilities](#model-format-capabilities)).

## Build identity

Every version string names the commit the binary was built from, as SemVer build metadata:

```text
$ syscribe --version
syscribe 0.67.0-dev+9cf454ce          # a build of main
syscribe 0.67.0-dev+9cf454ce.dirty    # built from a tree with uncommitted changes to tracked files
syscribe 0.67.0+1a2b3c4d              # a release
syscribe 0.67.0                       # the commit is unknown
```

The same string is in the MCP and LSP `serverInfo.version`, `export --resolved` `meta.syscribeVersion`, a
baseline's `tool_version` and the coverage records' `Basis.toolVersion`. `capabilities --json` keeps `version` as
the bare Cargo version and adds `build: {commit, dirty, release, source}`.

`crates/syscribe-model/build.rs` finds the commit, in this order:

1. **git** — the work tree the crate is built from (`git rev-parse HEAD`; `dirty` from `git status`);
2. **`SYSCRIBE_BUILD_COMMIT`** — a 40-hex commit in the environment (the release workflow sets it from
   `GITHUB_SHA`; `Cross.toml` passes it into the `cross` container, which has no git);
3. **`.cargo_vcs_info.json`** — written by `cargo package`;
4. **`crates/syscribe-model/build-commit.txt`** — marked `export-subst` in `.gitattributes`, so `git archive` and
   GitHub's source tarballs write the commit into it;
5. none — the bare version, `commit: null`, `source: "unknown"`.

The build script reruns only when `.git/HEAD`, the branch it names or `packed-refs` change, so
`dirty` is as of the last rerun, not the last edit of a file.

## Cutting a release

1. **Release commit** (`release: X.Y.Z — <headline>`): set the four crates (`crates/syscribe`,
   `crates/syscribe-model`, `crates/syscribe-server`, `crates/syscribe-fmi`) and `Cargo.lock` from `X.Y.Z-dev` to
   `X.Y.Z`, and add the release notes to [Releases](index.md) from the [template](#release-notes-template). If the
   cycle ends in a patch release instead of the planned minor, correct the `since` of that cycle's capability
   entries in the same commit (a `since` above the crate version fails `no_capability_is_newer_than_this_binary`).
2. **Tag** `vX.Y.Z` on that commit and push it. `.github/workflows/release.yml` first runs
   `.github/scripts/check-release-tag.sh "$GITHUB_REF_NAME"`, which fails the release when the tag is not exactly
   `v<crate version>` or the crate version carries a pre-release identifier; then it builds the seven targets with
   `SYSCRIBE_BUILD_COMMIT` set.
3. **Post-release `-dev` commit**, immediately after the tag: set the four crates and `Cargo.lock` to
   `X.(Y+1).0-dev` (`release: open X.(Y+1).0-dev`). From then on `main` is distinguishable from the release in
   `--version`, and a `W329`-advised `minVersion` of the next release can be followed on `main`.

## Release notes template

```markdown
## X.Y.Z — YYYY-MM-DD

**<one-line headline>**

<one paragraph: what a user can now do>

- **New:** … (#issue, REQ-…)
- **Changed:** …
- **Fix:** …
- **New codes:** …
- **Capabilities:** `<name>`, `<name>` (new `modelFormat` entries; "none" when the model format is unchanged)
```

## Model-format capabilities

`crates/syscribe-model/src/capabilities.rs` is the one registry of what each release added that a model can say:
`name` (camelCase, what an author writes), `since` (the first release that reads it), `covers` (fields, element
types, `.syscribe.toml` keys, value forms), the usage check `W329` runs, and `ref` (the issue). `capabilities
--json` reports it as `modelFormat`; `[syscribe] requires` refuses a build that lacks a listed name; `W329`
advises `requires` when a model uses one it does not list.

## Discoverability checklist

Every change ships these, not only the code and the spec:

- `syscribe template <Type>` (`template_str` in `crates/syscribe/src/query.rs`) for a new or changed type;
- `syscribe help <Type>` (`typehelp.rs`, `prompts/spec/fields.md`, `prompts/spec/types.md`);
- `help --search` keywords and a `prompts/help/tasks.md` recipe;
- per-command help in `prompts/help/<cmd>.md`;
- `explain <code>` / MCP `explain_finding`: a row in `prompts/spec/validation.md` and `docs/validation/rules.md`
  for every new code;
- the agent guide (`agentguide.rs`, `prompts/help/agent-guide.md`, `prompts/create-model.md`);
- the spec, `docs/model-guide`, `docs/cli`, the `.syscribe.toml` reference and the mkdocs navigation;
- **a `modelFormat` capability entry** in `crates/syscribe-model/src/capabilities.rs` whenever a model can say
  something an older release ignores: a new field, element type or `.syscribe.toml` key, a new value form of an
  existing key (`{{…}}` in a `features:` `value:`), a new meaning of a key on one type (`PlanningItem.priority`), or
  a new nested key (`evidence[].criterion`). `since` is the release being prepared (the core of the crate version),
  and the release notes name it on their `Capabilities:` line.
