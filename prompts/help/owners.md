# owners — which design elements, requirements and tests a source file serves

## SYNOPSIS
    syscribe -m <root> owners <path | directory | path#symbol>... [--json]

## DESCRIPTION
Before changing code, an agent (or a person) should know what the code is for: which design elements it
realises, which requirements those satisfy, and which tests to run afterwards (GH #485,
`ADR-SYS-HARNESS-001`). `owners` answers that from the model, read-only:

- **Design elements** — every element whose `implementedBy:` names the path itself (`exact`), a path inside
  the queried directory (`inside`), or a directory containing the path (`above`, the repository root
  included). A `path#symbol` entry names its file; asking for `path#symbol` matches entries without a
  symbol and entries with the same one, not a different symbol of the same file.
- **Requirements** — the requirements those elements `satisfies:`, with their status. A requirement whose
  own `implementedBy:` names the path is listed too.
- **Tests** — the TestCases that `verifies:` one of those requirements or design elements, and the
  TestCases whose own `sourceFile:` names the path (with everything they verify).

Entries are resolved exactly as `W023` and `trace-code` resolve them (`repo:`/`model:` prefixes, absolute,
otherwise model-root-relative); remote URIs and package references name no local code. The path you ask
about may be relative to the working directory, relative to the repository root, absolute, or `repo:`/
`model:`-prefixed. It is the reverse of `trace-code`, which lists the code nothing names; `impact --files`
goes further and walks everything a change reaches.

Exit `0` (also when nothing names the path), `1` on a usage error or a path outside the repository. The MCP
tool `owners` returns the same data.

**Code in another git repository.** A path is looked up relative to the repository root (`repo_root` in
`.syscribe.toml`, else the model's git work tree). Code in a git submodule is inside it. For a sibling checkout
(`ws/sys/model`, `ws/code`), set `repo_root = "../.."` (the common parent) and name the code
`repo:code/src/…`; without it such a path is refused as outside the repository, with this hint. `repo_root`
moves the base of every `repo:` path in the model. Guide: docs/model-guide/code-in-other-repositories.md.

## OPTIONS
    --json   `{schemaVersion, results: [{query, path, symbol?, designElements: [{id, qualifiedName, type,
             name?, status?, names: [{entry, via, relation}]}], requirements: [{…, satisfiedBy}],
             tests: [{…, testLevel?, verifies, sourceFile?}]}]}`.

## EXAMPLES
    syscribe -m model/ owners crates/syscribe-model/src/fileless.rs
    syscribe -m model/ owners crates/syscribe/src --json
    syscribe -m model/ owners repo:crates/syscribe/src/claim.rs#cmd_claim

## SEE ALSO
    trace-code, impact (--files), who-verifies, trace, guard
