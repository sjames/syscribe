---
type: Requirement
id: REQ-TRS-INIT-001
name: "init starts a new, valid model in one command"
status: draft
reqDomain: software
reqClass: system
tags:
  - cli
  - agents
  - authoring
---

`syscribe init` shall create the smallest model that validates clean, in one command that needs
no existing model and no `-m`, and tell the user what to do next (GH #576).

1. {#layout} `init [<dir>]` creates `<dir>/model/_index.md` (`type: Package`) and
   `<dir>/model/.syscribe.toml`; `<dir>` defaults to the current directory and is created when
   absent. With an explicit `-m <path>` (and no `<dir>`) the model is created at `<path>`. No other
   package is created. The `.syscribe.toml` is valid, so every command run inside the model tree
   finds the model root without `-m`.
2. {#name} The root package's `name:` is `--name <name>` when given; otherwise it is derived from
   the directory name: a name that is already a basic name (`^[A-Za-z_][A-Za-z0-9_]*$`) is kept,
   any other is split into runs of ASCII letters and digits, each run's first letter is upper-cased
   and the runs are joined (`my-project` becomes `MyProject`), with `_` prefixed when the result
   would start with a digit and `Model` when nothing is left.
3. {#clean} On the created model `validate` reports 0 errors and 0 warnings, and `mcp` starts.
4. {#refuse} `init` never overwrites. When the model directory already exists and is not empty,
   or the target directory or one of its ancestors already holds a `.syscribe.toml`, it writes
   nothing and exits `1`, naming what it found; running it twice therefore changes nothing the
   second time.
5. {#policy} `--agent-policy` adds an `[agents]` table: `require_by = true`,
   `require_before_done = ["evidence", "validate"]`, `human_only_status` for an approved
   Requirement and an accepted ADR, and `human_only_answers = true`. `policy` reports no ignored
   entries for it, and `validate` stays clean. Without the flag no policy is written.
6. {#guide} `--agent-guide <file>` writes the agent-guide region of `<file>` (relative to `<dir>`)
   through the same code path as `agent-guide --write`, leaving the rest of an existing file
   untouched; a file with damaged markers is refused before anything is written.
7. {#next} After writing, `init` prints the next steps, including the `claude mcp add` command with
   the absolute paths of the running executable and of the model filled in; it never runs that
   command. Without `--agent-policy` the next steps mention it.
8. {#dry-run} Every write goes through the shared write layer, so `--dry-run` lists what would be
   written and writes nothing.
