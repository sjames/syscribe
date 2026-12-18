# init — start a new model in one command

## SYNOPSIS
    syscribe init [<dir>] [--name <name>] [--agent-policy] [--agent-guide <file>]
        [--harness claude-code|agents-md|cursor]... [--dry-run]

## DESCRIPTION
Starts a new model, the first thing to run in a project. Needs no existing model and no `-m`.
In `<dir>` (default: the current directory, created when absent) it writes two files:

- `model/_index.md`: the root package (`type: Package`) with a `name:`;
- `model/.syscribe.toml`: marks the model root, so every command run anywhere inside `model/`
  finds the model without `-m`. It holds only comments that point to the most useful tables.

That model validates with 0 errors and 0 warnings, and `syscribe -m model mcp` serves it. No
other packages are created: add `Requirements/`, `Design/`, `Plan/` and so on when there is
something to put in them.

**The name.** `--name <name>` sets the root package's `name:`. Without it the name comes from the
directory: a directory name that is already a basic name (`^[A-Za-z_][A-Za-z0-9_]*$`) is used as
it is; otherwise each run of ASCII letters and digits becomes a word with its first letter
upper-cased, and the words are joined: `my-project` becomes `MyProject`, `2024 plan` becomes
`_2024Plan` (a leading digit gets `_`), and a name with no letters or digits becomes `Model`.

**Never overwrites.** When `model/` already exists and is not empty, or `<dir>` or a directory
above it already holds a `.syscribe.toml` (you are inside a model), `init` writes nothing and exits
`1`. Running it twice changes nothing the second time.

**Next steps.** After writing, `init` prints what to do next, including the command that registers
the MCP server with Claude Code, with the absolute paths of this `syscribe` executable and of the
model filled in. It prints that command; it does not run it, because it changes configuration
outside the project.

`-m <path>` (without `<dir>`) creates the model at `<path>` instead of `<dir>/model`, and the
name is derived from the last component of `<path>`. `SYSCRIBE_MODEL` and model-root discovery
are not used: `init` only creates.

## OPTIONS
    <dir>                 The project directory (default: the current directory). The model is
                          created in <dir>/model.
    --name <name>         The root package's name (default: derived from the directory name).
    --agent-policy        Also write an [agents] table: require_by = true,
                          require_before_done = ["evidence", "validate"], human_only_status for an
                          approved Requirement and an accepted ADR, and human_only_answers = true.
                          `syscribe policy` shows how it is read. Opt-in.
    --agent-guide <file>  Also write the agent-guide region of <file> (relative to <dir>), e.g.
                          AGENTS.md or CLAUDE.md, the same way `agent-guide` writes it: only the
                          marked region is written and the rest of an existing file is left alone.
    --harness <h>         Also write the configuration of an agent harness (repeatable), in <dir>,
                          as agent-guide --harness writes them: claude-code (CLAUDE.md and a
                          merged .claude/settings.json with the guard hook), agents-md (AGENTS.md),
                          cursor (.cursor/rules/syscribe.mdc). An unknown harness writes nothing.
    --dry-run             List what would be written and write nothing.

## EXIT STATUS
    0  the model was created (or, with --dry-run, would be)
    1  a usage error, an existing model or non-empty model/ directory, or a file that cannot be written

## EXAMPLES
    syscribe init
    syscribe init --name RateLimiter --agent-policy --agent-guide AGENTS.md
    syscribe init my-project --dry-run
    syscribe init --agent-policy --harness claude-code --harness cursor

## SEE ALSO
    validate, mcp, policy, agent-guide, check-staged, template, next-id
