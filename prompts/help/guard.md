# guard — may an agent write these files? ([agents] protected_paths, and a pre-tool hook for agent harnesses)

## SYNOPSIS
    syscribe [-m <root>] guard <path>... [--json]
    syscribe [-m <root>] guard --hook claude-code        (reads the hook input on stdin)

## DESCRIPTION
An agent harness's own file tools (Claude Code's Write and Edit, an editor agent's file edits) do not go
through syscribe's guarded-write engine, so the `[agents] protected_paths` of `.syscribe.toml` are not
enforced on them (GH #485, `ADR-SYS-HARNESS-001`). `guard` answers the question for any path: it applies
the exact rule the write guard applies — each path is matched against the globs both as written relative
to the repository and relative to the model root, so either spelling of a glob works.

    [agents]
    protected_paths = ["model/Safety/**", ".syscribe/**"]

A path outside the repository and the model is allowed (the policy covers the project only). Without an
`[agents]` table, or with no `protected_paths`, every path is allowed. The model root is found like every
other command (`-m`, `SYSCRIBE_MODEL`, the nearest `.syscribe.toml` above the working directory); `guard`
reads only `.syscribe.toml`, never the model, so it is fast enough to run before every edit.

**As a Claude Code hook.** `--hook claude-code` reads Claude Code's `PreToolUse` input on stdin
(`{tool_name, tool_input, cwd, …}`; unknown fields are ignored). For `Write`, `Edit` and `MultiEdit` it
checks `tool_input.file_path`; for `NotebookEdit`, `notebook_path` (else `file_path`). Backslashes are
read as `/`, and a relative path is read against the input's `cwd`. Any other tool is allowed at once.

- Allowed: exit 0 and print nothing. `guard` never answers `allow`, which would skip your own
  permission prompts.
- Protected: print a `permissionDecision: "deny"` object whose reason names the rule and the glob, and
  exit 0. Claude Code blocks the call and shows the reason to the agent.
- Anything it cannot judge (input that is not JSON, a write tool with no path, an unreadable or
  unparseable `.syscribe.toml`, a missing model directory): exit 2 with the message on stderr, which
  blocks the call. A broken guard fails closed.

Wire it in `.claude/settings.json`:

    {"hooks": {"PreToolUse": [{"matcher": "Write|Edit|MultiEdit|NotebookEdit",
      "hooks": [{"type": "command", "command": "syscribe -m model/ guard --hook claude-code"}]}]}}

**What it does not cover.** Shell commands are not parsed: variables, scripts and pipes escape any parse,
so checking them would give false assurance. A protected file changed through a shell, or by a harness
with no hooks, is caught at commit time by `check-staged --install-hook` and by the `W760` audit.

## OPTIONS
    --json             `{schemaVersion, configured, allowed, paths: [{path, allowed, outsideRepository?,
                       rule?, pattern?, reason?}]}`.
    --hook <harness>   Read a harness's pre-tool hook input on stdin and answer in its format.
                       Supported: claude-code.

## EXIT CODES
    0  every path is allowed (with --hook: the call is allowed, or denied in the hook's own format)
    1  a path is protected (one `Refusing:` reason per path on stderr), or a usage error
    2  with --hook only: the input or the configuration could not be read (the call is blocked)

## EXAMPLES
    syscribe -m model/ guard model/Requirements/Cli/REQ-TRS-NEXT-001.md crates/syscribe/src/main.rs
    syscribe -m model/ guard model/.syscribe/results.json --json
    echo '{"tool_name":"Write","tool_input":{"file_path":"/repo/model/Safety/HZ.md"},"cwd":"/repo"}' \
      | syscribe -m /repo/model guard --hook claude-code

## SEE ALSO
    policy, check-staged, owners, claim
