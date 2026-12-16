# Authoring benchmark

Is a Syscribe model easier for a language model to write than SysML v2 text? The benchmark
under `bench/` measures it the way SysMBench (arXiv 2508.03215) measured SysML generation. A
model is given a natural-language description of a system and asked to write the model. The
result is scored against a reference model by its validation findings and by how many of the
reference's claims it reproduces. The design is `ADR-SYS-BENCH-001`, and the requirements are
`REQ-TRS-BENCH-001` to `REQ-TRS-BENCH-005`.

## Task sets

| Folder | Tasks | Origin | Licence |
|---|---|---|---|
| `bench/tasks/` | `BENCH-001` to `BENCH-012` | Written for this project. The domains follow SysMBench's mix, which is heavy on vehicles, and the difficulty runs from 1 to 5. | The repository's own |
| `bench/tasks-epl/` | `BENCH-EPL-001` to `BENCH-EPL-005` | Ported from the example models of [SysML-v2-Release](https://github.com/Systems-Modeling/SysML-v2-Release), each with a newly written description. `source:` names the upstream file. | EPL-2.0 (`LICENSE`, `NOTICE` in the folder) |

SysMBench's own 151 scenarios are not included, because the dataset states no licence. The EPL
ports are the nearest openly licensed stand-in: SysMBench collected its models from the same
repository.

A task is a folder holding two things:

- `task.md`: frontmatter `id`, `domain`, `difficulty`, `constructs` and, for a port, `source`.
  The body is the **explicit** tier: it names every identifier in backticks and spells out every
  typing, connection and link, so that only the format is under test.
- `natural.md`: the **natural** tier, a second description of the same reference written as a
  requirements brief. It has no backticks and no modelling vocabulary (part definition, port,
  attribute, typed by, satisfies, …). Names are written as ordinary words, so the model decides
  for itself what is a definition, a usage, a port or a connection, and what each is called.
  Only the stable ids stay verbatim.
- `reference/`: a model root that `syscribe validate` accepts with no error.

The description names every stable id (`REQ-…`, `TC-…`) the reference uses, so a requirement
can be matched without guessing its id.

## Scoring

`bench/score.py <generated> <reference> [--json]` reads both models through `syscribe export` and
`syscribe validate --json`. It uses the standard library only.

- **Validity:** error and warning counts, and the codes raised. `valid` means no error.
- **Agreement:** precision, recall and F1 over typed claims, for each class and micro-averaged:

  | Class | Claim |
  |---|---|
  | `element` | (type, key) for every element except packages |
  | `feature` | (owner, feature name), from a `features:` entry or from a usage element owned by a non-package element |
  | `relation` | (subject, field, target) for `supertype`, `typedBy`, `subsets`, `redefines`, `satisfies`, `verifies`, `derivedFrom`, `refines`, `allocatedTo`, `allocatedFrom`, and a feature's `type` |
  | `connection` | (from, to), from `connections:` in either form |
  | `value` | (owner, feature, value, unit) |

  An element's key is its `id` when it has one, and otherwise its name. Names are compared in
  lower case with only letters and digits kept. A reference is compared by its last `::`
  segment. Equivalent forms score the same: `type: X` and `type: Port` + `typedBy: X` on a
  feature, and the three allocation forms (`allocatedTo:` on the source, `allocatedFrom:` on the
  target, an `Allocation` element). A unit is likewise compared by its last segment (`SI::W` matches `W`), and a
  number by its value (`90` matches `90.0`). Package placement does not affect any score.
- **Name alignment.** Before claims are compared, each generated element name is paired with at
  most one reference element name, and each feature name with at most one feature name
  (`bench/align.py`). The pairing is one-to-one and deterministic. Exact matches pair first, then
  the rest greedily on word-set similarity of at least 0.5 (so `FlowCommandPort`↔`FlowCmdPort`
  pairs, but `Vessel`↔`Tank` does not). Names of elements with a stable id are never aligned.
  The report lists every pair made, and also gives the **strict** scores, computed without
  alignment. `--strict` makes the strict scores the headline.
- **Further equivalences:**
  - A usage written as a child file of its owner (`System/pump.md`) scores as the owner's
    `features:` entry.
  - A valued feature with no type is typed by its value (`120` Integer, `2.5` Real).
- **`validF1`** is the micro F1 when the model is valid, and otherwise 0. It is the headline
  number.

Matching is exact, with no language-model judge, so scores are deterministic and free to compute.
This makes it **stricter than SysMEval**, which has GPT-4.1 judge whether two claims mean the
same thing. A renamed element loses its claims here, where SysMEval may accept it. Fields not
listed above (bodies, Gherkin scenarios, states and transitions, status) are not scored.

## Running

```bash
cargo build --package syscribe

# Check the harness without calling a model: every reference is copied as the "output".
python3 bench/run.py --reference-as-output --run dry

# A real run with the bundled Claude Code agent. Keep --results outside the repository.
python3 bench/run.py --results /tmp/bench-results --run sonnet --timeout 900 \
    --agent-cmd "$PWD/bench/agents/claude-code.sh claude-sonnet-5-5"

# The natural tier (natural.md instead of task.md)
python3 bench/run.py --tier natural --results /tmp/bench-results --run sonnet-natural \
    --agent-cmd "$PWD/bench/agents/claude-code.sh claude-sonnet-5-5"

# Re-score a finished run with the current scorer (after a scorer change)
python3 bench/run.py --rescore /tmp/bench-results/sonnet-natural

# A subset, a single task set
python3 bench/run.py --reference-as-output --sets tasks --tasks BENCH-001,BENCH-002
```

Any command that reads the prompt on stdin and writes the model into its working directory can
be the agent. The model under test must not see the reference models, and in the first trial
runs it did: agents searching the repository for syntax examples found the reference for their
own task. `bench/agents/claude-code.sh` prevents that. It copies `syscribe` to a temporary
directory (its path would otherwise lead to this repository), denies the file tools any access
to the repository, loads no MCP server, and logs every tool call as stream-json. `run.py` then
marks a task as **contaminated** when its log names a task folder. `summary.md` flags such
tasks, and gives the overall figures again with them excluded.

The prompt is the output of `syscribe --agent-instructions`, then a short instruction, then the
task description. Each task gets `prompt.md`, `model/` and `agent.log` under
`<results>/<run>/<task-id>/`. The run as a whole gets:

- `scores.json`: per-task reports, the agent's exit status, run time and any timeout;
- `summary.md`: mean `validF1`, mean F1 and valid fraction, overall and by set, domain and
  difficulty.

The tests are `python3 -m unittest discover -s bench/tests` (`TC-TRS-BENCH-001` to `-003`).

## Results (2026-12-16)

Two models were tested through `bench/agents/claude-code.sh` (Claude Code in print mode, with
`syscribe` on `PATH` and no access to the repository), both on both tiers, at syscribe 0.66.0.
That is 17 tasks in 4 runs, each run once. The raw data is in
`docs/research/benchmark-runs/2026-12-16/`. No task was contaminated or timed out.

| Model | Tier | Mean validF1 | Mean strict F1 | Valid | Own tasks | EPL tasks | Cost | Wall time |
|---|---|---|---|---|---|---|---|---|
| Haiku 5.5 | explicit | **0.982** | 0.982 | 17/17 | 0.996 | 0.948 | $0.97 | 19 min |
| Sonnet 5.5 | explicit | **0.977** | 0.977 | 17/17 | 0.997 | 0.931 | $7.78 | 14 min |
| Haiku 5.5 | natural | **0.637** | 0.538 | 17/17 | 0.648 | 0.611 | $1.41 | 26 min |
| Sonnet 5.5 | natural | **0.757** | 0.671 | 17/17 | 0.759 | 0.751 | $8.33 | 17 min |

Precision and recall per claim class, natural tier (pooled over the tasks):

| Class | Haiku P / R | Sonnet P / R |
|---|---|---|
| element | 0.78 / 0.81 | 0.86 / 0.91 |
| feature | 0.57 / 0.66 | 0.72 / 0.74 |
| relation | 0.47 / 0.54 | 0.67 / 0.70 |
| connection | 0.22 / 0.37 | 0.66 / 0.66 |
| value | 0.89 / 0.82 | 0.90 / 0.85 |

### What the results show

- **Every model was valid: 68 runs, 0 errors.** Each agent ran `syscribe validate` 8 to 10
  times per task and fixed what it reported. With the authoring prompt and the validator in the
  loop, even the small model never handed in a model with an error. Validity is therefore not
  where the difficulty lies, and `validF1` equals F1 in every run.
- **The format itself costs almost nothing.** With the modelling decisions spelled out (the
  explicit tier), both models reproduce 98% of the reference's claims. The losses are in the
  EPL ports, on SysML constructs with the least guidance in the authoring prompt: redefinition,
  subsetting, and nested usages carrying their own values.
- **The difficulty is modelling judgement.** Given a requirements brief (the natural tier), the
  models find the elements (element recall 0.81 and 0.91) and the values (0.82 and 0.85), but
  not how they are wired. Connections and relations are where they lose most, because a
  connection is scored only if the model chose the same usage and port names at both ends as
  the reference. Haiku invents connections (precision 0.22). Sonnet's are right two times in
  three.
- **The larger model earns its cost only when it has to judge.** On the explicit tier Haiku
  equals Sonnet at an eighth of the cost. On the natural tier Sonnet is 12 points ahead.
- **Name alignment matters, and it does not inflate the score.** The gap between aligned and
  strict F1 (about 9 points on the natural tier) is choices like `baySensor` against `sensor`,
  or `FlowCommandPort` against `FlowCmdPort`. All 65 pairs made in these runs were checked by
  hand, and each names the same thing.

### Against SysMBench

SysMBench's best SysMEval-F1 is 62% (Qwen3-32B, single-shot SysML). Sonnet's natural-tier
`validF1` of 0.757 (0.671 strict) is above that figure, but the numbers are **not comparable**:

- the tasks differ, and only the five EPL ports share a source with SysMBench;
- the models differ, and these are much stronger;
- these agents iterate against a validator, whereas SysMBench generates in a single shot;
- the matching differs: exact names with alignment here, an LLM judge there.

So the results are consistent with Markdown plus YAML being easy to write, but they do not
isolate the format. Isolating it needs a **SysML v2 arm**: the same agents, the same natural
descriptions and the same scorer, writing SysML v2 text instead. That text would be scored
after ingesting it through `sysmlSubmodel:`. The five EPL tasks already have their upstream
SysML as a check.

### Limits

- There are 17 tasks with one run each, so per-task variance is unknown.
- The tasks and their descriptions were written by a Claude model, the same family as the models
  under test.
- The natural descriptions still give most element names as words.
- Only the fields listed under Scoring are scored. Gherkin, transitions, action steps and bodies
  are not.

### Defects the runs exposed

- A `connections:` list nested inside a `features:` entry is silently ignored. `validate`
  reports nothing (Haiku, BENCH-EPL-001), so the agent believes its model is complete.
