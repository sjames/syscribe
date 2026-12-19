---
type: Requirement
id: REQ-TRS-TRACECODE-005
name: "trace-code refuses a root outside the repository root and owners points to repo_root"
status: draft
reqDomain: software
reqClass: system
tags:
  - cli
  - multi-repo
---

Code kept in another git repository shall either be traced correctly or be reported as a configuration problem that says what to do; `trace-code` shall never list code it can never trace (GH #589).

## Behavior

- A `[traceCode]` root is resolved against the repository root (`repo_root` in `.syscribe.toml`, else the git work tree) and compared by its resolved path. A root that resolves outside the repository root is a configuration problem: `trace-code` exits `1` and `validate` raises `W328`, with a message that names the root and suggests setting `repo_root` to a common parent (or a git submodule). None of its files is listed as untraced, `validate = true` raises no `W326` for them, and `--write-baseline` records nothing from it.
- A root that passes through `..` but resolves inside the repository root (`model/../src`) is accepted; its units are named by their resolved repository-relative path, so they match `implementedBy:`/`sourceFile:` entries as usual.
- `owners` on a path outside the repository root still exits `1` (CLI) or returns an error (MCP `owners`), and the message suggests `repo_root`.
- With `repo_root` set to the common parent of a sibling checkout, `owners` and `trace-code` resolve code in the other repository; code in a git submodule works without it.
- The guide `docs/model-guide/code-in-other-repositories.md` covers both layouts and is named by `syscribe help trace-code` and `syscribe help owners`.
