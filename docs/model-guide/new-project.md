# Start a project with an agent

This page sets up an empty model that a coding agent can work in, and shows the commands you
and the agent use from then on. You need the `syscribe` binary and a git repository.

For the idea behind it, see the [home page](../index.md). For writing a whole model from a
description in one go, see [LLM-Assisted Modeling](llm-workflow.md).

## 1. Install

On Linux or macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/sjames/syscribe/main/install.sh | sh
```

This puts `syscribe` in `~/.local/bin`. The
[README](https://github.com/sjames/syscribe#installation) covers Windows, other install
directories and building from source.

## 2. Create an empty model

In the root of your project:

```bash
syscribe init
syscribe -m model validate
```

`init` writes two files, `model/_index.md` (the root package, named after the directory:
`my-project` becomes `MyProject`; pass `--name` to choose) and `model/.syscribe.toml`, which
marks the model root so that commands run inside `model/` find it without `-m`. The second
command should report `0 errors, 0 warnings`. You or the agent add packages such as
`Requirements/` and `Plan/` when there is something to put in them.

`init` never overwrites: in a directory that already has a model it writes nothing and exits 1.
Add `--dry-run` to see what it would write. Two options do steps 3 and 4 below in the same
command: `--agent-guide AGENTS.md` writes the agent instructions, and `--agent-policy` writes the
`[agents]` table shown in step 4. `init` ends by printing the next steps, including the
`claude mcp add` line below with the absolute paths filled in.

## 3. Connect the agent

=== "Claude Code"

    Run this in the project root, so that `$PWD` gives the model's absolute path:

    ```bash
    claude mcp add syscribe -- "$HOME/.local/bin/syscribe" -m "$PWD/model" mcp
    ```

=== "Other MCP clients"

    Most clients take a JSON block like this one. Write the paths out in full, because JSON
    does not expand `~` or `$HOME`.

    ```json
    {
      "mcpServers": {
        "syscribe": {
          "command": "/home/you/.local/bin/syscribe",
          "args": ["-m", "/abs/path/to/model", "mcp"]
        }
      }
    }
    ```

=== "No MCP"

    An agent that can run shell commands needs only instructions:

    ```bash
    syscribe -m model agent-guide --write AGENTS.md
    ```

    This writes a marked block into `AGENTS.md` and leaves the rest of the file alone. The block
    is generated from your model and its settings, so run the command again when they change.
    `agent-guide --check AGENTS.md` fails in CI when it is out of date.

Add `--read-only` after `mcp` if the agent should look at the model but not change it.

## 4. Decide what the agent may do alone

Without any settings, an agent can mark its own work done and approve its own requirements. To
change that, run `syscribe init --agent-policy` when you create the model, or add an `[agents]`
table to `model/.syscribe.toml` yourself. `--agent-policy` writes these rules, without `actors`:

```toml
[agents]
actors = ["claude"]          # git authors that count as agents in the history check
require_by = true            # every change made with a command names who made it
require_before_done = ["evidence", "validate"]
human_only_status = { Requirement = ["approved"], ADR = ["accepted"] }
human_only_answers = true    # questions recorded on a task are yours to answer
```

Check how it was read with `syscribe -m model policy`. You then approve things yourself, either
in an editor or with `--as-human`:

```bash
syscribe -m model set REQ-RL-005 status=approved --as-human
```

These rules apply to Syscribe's commands and MCP tools. An agent with a shell can still edit the
files directly, so treat them as a guard rail and not as a security boundary. Running
`syscribe -m model validate` in CI also checks recent commits made by the agents it can identify
(`W760`, `W761`).

## 5. Talk about the project first

Ask the agent to set up the model and then stop:

> Set the model up for this project (id prefix RL) and tell me briefly what you set up and what
> we should talk about next. Don't invent design decisions yet.

From there, an order that works is: discuss the options, record the decision, write a few
requirements, write the test cases, plan the work, then implement it. The
[rate limiter example](https://github.com/sjames/syscribe/tree/main/examples/chat-to-code) lists
every message a person sent in a session like that, and what came out of it.

## 6. Work through the plan

Tasks are `PlanningItem` files. These commands cover a task from start to finish:

| Question | Command |
|---|---|
| What can be started now? | `syscribe -m model next` |
| What do I need to know about it? | `syscribe -m model context PI-RL-006` |
| Who is working on it? | `syscribe -m model claim PI-RL-006 --by claude` |
| What is waiting for a decision? | `syscribe -m model questions --open` |
| Is it finished? | `syscribe -m model done PI-RL-006` |
| How far along is the whole plan? | `syscribe -m model steps PI-RL-001` |

`done` exits with 2 and lists what is missing when the task is not ready, so a script or an agent
hook can use it as a stop condition. A claim tells other agents that a task is taken. It does not
lock any files.

`done` checks that evidence exists and that the requirements the task achieves have tests. It
cannot tell whether a test is a good one. That is still your review.

## 7. Keep the model valid

```bash
syscribe -m model check-staged --install-hook   # check what each commit touches
```

In GitHub Actions:

```yaml
- uses: actions/checkout@v4
- uses: sjames/syscribe@v0
  with:
    model-path: model/
```

## Next

- [Requirements & Test Cases](requirements.md) and [Architecture Decisions](adrs.md) describe the
  files the agent writes.
- [CLI reference](../cli/index.md) has every command and the full list of `[agents]` settings.
- [LLM-Assisted Modeling](llm-workflow.md) covers the authoring prompt, planning gates and
  change requests.
