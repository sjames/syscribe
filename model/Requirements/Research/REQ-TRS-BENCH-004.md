---
type: Requirement
id: REQ-TRS-BENCH-004
name: "The benchmark harness shall run a user-supplied agent command on every task and score the output, with a no-model dry run"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BENCH-001]
breakdownAdr: ADR-SYS-BENCH-001
tags:
  - research
  - benchmark
---

`bench/run.py` **shall**, for every task of the task sets it is given:

1. build the prompt from the output of `syscribe --agent-instructions`, followed by the body of
   the task's `task.md` and an instruction to write the model into the current directory;
2. run the `--agent-cmd` command with the prompt on its standard input, in a fresh, empty output
   directory `bench/results/<run>/<task-id>/model/`, and stop it once `--timeout` seconds have
   passed;
3. score the output against the reference with `bench/score.py`.

It **shall** write `scores.json` (one entry per task, the per-task reports of `REQ-TRS-BENCH-003`
together with the agent's exit status and run time) and `summary.md` (mean `validF1`, mean F1,
the valid fraction, and those figures for each task set, domain and difficulty).
A task whose agent log names a task folder (`bench/tasks`, `bench/tasks-epl`, or a path
containing `/reference/`) **shall** be recorded as `contaminated`, marked in `summary.md`, and
`summary.md` **shall** then add the overall figures with contaminated tasks excluded. The bundled
agent `bench/agents/claude-code.sh` **shall** run the agent with no path to the repository on its
`PATH`, deny file-tool access to the repository, and log every tool call.

`--reference-as-output` **shall** copy each reference into the output directory in place of
running an agent. `--tasks` **shall** select task ids. `--tier explicit|natural` **shall** choose the description
shown: the body of `task.md` (default) or `natural.md`. `--rescore <run-dir>` **shall**
recompute every task's score from the saved outputs of a run with the current scorer, keeping
the agent data. The prompt **shall not** contain anything
from `reference/`.

**Acceptance criteria:** `run.py --reference-as-output` over both task sets gives `validF1` = 1.0
for every task and writes both files. With a stub agent command that writes nothing, every task
scores 0 and the run completes. With a stub that sleeps past `--timeout`, the task is recorded
as timed out. A stub agent that prints a task-folder path is recorded as contaminated, and one that prints
nothing is not. With `--tier natural` the prompt holds the task's `natural.md` and not its `task.md` body.
`--rescore` of a run whose output was replaced by the reference gives `validF1` 1.0. The saved
prompt of every task contains the task body and nothing from its
`reference/` directory.
