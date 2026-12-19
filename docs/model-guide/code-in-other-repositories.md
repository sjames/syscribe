# Code in Other Git Repositories

`GUIDE · CODE ELSEWHERE`

The model and the code it describes do not have to share a git repository. Two layouts are common:

- **A git submodule** — the code repository is checked out inside the model's repository (`sys/code/`).
- **A sibling checkout** — the repositories sit side by side under one parent, as a Google `repo`
  manifest or a hand-made workspace lays them out (`ws/sys/`, `ws/code/`).

Every local path the model names — `implementedBy:`, a TestCase's `sourceFile:`, an evidence `path:`, a
`[traceCode]` root — is read relative to **the repository root**: `repo_root` in `.syscribe.toml` when
it is set, otherwise the git work tree that contains the model. `owners`, `trace-code` and `W023` all
work from it, so the only question is whether the code lies under it.

This page is about code. A *model* split across repositories is
[Multi-Repository Composition](multi-repo.md) (`[repos]`).

## A git submodule — nothing to configure

The submodule lies inside the model's work tree, so it is already under the repository root:

```
sys/                 # git repository `sys`, the repository root
  .gitmodules
  model/             # the model
  code/              # git submodule `code`
    src/brake.c
```

```toml
# sys/model/.syscribe.toml
[traceCode]
roots = ["code/src"]
units = [{ kind = "file", extensions = ["c"] }]
```

```yaml
# sys/model/Brake.md
implementedBy: [repo:code/src/brake.c]
```

`syscribe owners code/src/brake.c` finds `Brake`, and `trace-code` reports only the files nothing names.

## A sibling checkout — set `repo_root` to the common parent

```
ws/
  sys/model/         # git repository `sys`: the model
  code/src/          # git repository `code`
```

Here `code/` is outside the model's work tree. Point `repo_root` at the common parent, and write every
path relative to it:

```toml
# sys/model/.syscribe.toml
repo_root = "../.."          # ws/, relative to the model root

[traceCode]
roots = ["code/src"]
units = [{ kind = "file", extensions = ["c"] }]
```

```yaml
# sys/model/Brake.md
implementedBy: [repo:code/src/brake.c]
```

!!! warning "`repo_root` moves every `repo:` path"
    `repo_root` is the base of **every** `repo:` path in the model, not only the ones naming the other
    repository. When you set it on an existing model, put the model repository's directory in front of
    the paths that already exist: `repo:crates/foo` becomes `repo:sys/crates/foo`. `W023` lists every
    path that no longer resolves.

## What goes wrong without it

A `[traceCode]` root such as `../code/src` resolves outside the repository root. Its files could
never be traced — `implementedBy:` entries outside the root name nothing — so `trace-code` refuses the
root rather than listing them: it names the root and suggests `repo_root` (exit `1`; `W328` in
`validate` with `[traceCode] validate = true`), and `--write-baseline` records nothing from it. A root
that only passes through `..` and stays inside, such as `model/../src`, is accepted and its units are
named by their resolved path (`src/…`).

`syscribe owners <path>` on a path outside the repository root exits `1` with the same suggestion, in
the CLI and the MCP `owners` tool.

## See also

- `syscribe help trace-code`, `syscribe help owners`
- [Traceability — implementation trace](traceability.md)
