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
  The body is the description, and it is the only text the model under test is shown.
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
  segment. Package placement does not affect any score.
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

# A real run. The command reads the prompt on stdin and writes the model into its working
# directory. Keep --results outside the repository: an agent with file access could
# otherwise read the reference models under bench/.
python3 bench/run.py --results /tmp/bench-results --run sonnet \
    --agent-cmd 'claude -p --model claude-sonnet-5-5 --allowedTools Write,Bash' --timeout 900

# A subset, a single task set
python3 bench/run.py --reference-as-output --sets tasks --tasks BENCH-001,BENCH-002
```

The prompt is the output of `syscribe --agent-instructions`, then a short instruction, then the
task description. Each task gets `prompt.md`, `model/` and `agent.log` under
`<results>/<run>/<task-id>/`. The run as a whole gets:

- `scores.json`: per-task reports, the agent's exit status, run time and any timeout;
- `summary.md`: mean `validF1`, mean F1 and valid fraction, overall and by set, domain and
  difficulty.

The tests are `python3 -m unittest discover -s bench/tests` (`TC-TRS-BENCH-001` to `-003`).

## Results

No baseline has been run yet (`PI-BENCH-005`). Once one has, this section will report each
model's mean `validF1`, mean F1 and valid fraction, separately for the two task sets, beside
SysMBench's best published SysMEval-F1 of 62% (Qwen3-32B). Those figures are not directly
comparable, for two reasons: the tasks differ, and exact matching is stricter than a language
model's judgement.
