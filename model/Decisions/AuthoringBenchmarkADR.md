---
type: ADR
id: ADR-SYS-BENCH-001
name: "The authoring benchmark is a task folder and a stdlib Python scorer outside the binary, comparing typed claims"
status: accepted
date: 2026-12-16
tags:
  - research
  - agents
  - benchmark
amendments:
  - date: 2026-12-16
    by: claude
    reason: Natural description tier, scorer name alignment and isolated agent, added after the first baseline at the owner's request (2026-12-16 session)
    kind: scope-change
    ref: PI-BENCH-001#Q1
  - date: 2026-12-16
    by: claude
    reason: SysML v2 control arm (addendum point 7), for PI-BENCH-006
    kind: scope-change
    ref: PI-BENCH-006#Q1
---

## Context

`REQ-TRS-BENCH-001` (GH #552, item 12) asks whether Markdown plus YAML is easier for a language
model to write than SysML v2 text. SysMBench (arXiv 2508.03215) gives the comparison point: 151
natural-language descriptions with reference SysML models, and a best SysMEval-F1 of about 62%.
SysMEval has GPT-4.1 break each model into "atomic modelling claims" and judge which claims
match.

Three questions had to be settled before anything was built. The project owner decided them on
2026-12-16:

1. **Where the tasks come from.** SysMBench states no dataset licence and links no repository.
   Its models were collected from the `Systems-Modeling/SysML-v2-Release` repository, which is
   EPL-2.0.
2. **Where the scorer lives:** in the `syscribe` binary, or beside it.
3. **Who runs the baseline.** The baseline calls a language model on every task, which costs API
   credits.

## Decision

1. **Two task sets, licensed separately.**
   - `bench/tasks/`: descriptions and reference models written for this project, under the
     repository's own licence. The domains follow SysMBench's mix, and so does the difficulty
     (1–5).
   - `bench/tasks-epl/`: tasks ported from the example models of `SysML-v2-Release`. Each task
     names the upstream file it came from. The folder carries its own `LICENSE` (EPL-2.0) and a
     `NOTICE`. These tasks are the closest available stand-in for SysMBench's own scenarios,
     whose text we do not copy.

   A task is a directory `<TASK-ID>/` holding:
   - `task.md`: frontmatter `id`, `domain`, `difficulty`, `constructs` (the Syscribe types the
     reference uses) and, for EPL tasks, `source`. The body is the natural-language description,
     the only text a model under test is shown.
   - `reference/`: a model directory that `syscribe validate` accepts with no error.

   A description names every stable id it expects (`REQ-…`, `TC-…`), so an id-identified element
   can be matched without guessing.

2. **The scorer is `bench/score.py`.** It is Python 3 using only the standard library, and it
   calls the `syscribe` binary. Like the TVR tooling, it stays outside the binary, so the
   benchmark can change without a release. It reads a model only through `syscribe export`
   (JSON) and `syscribe validate --json`, and so sees the model exactly as the tool does. Its
   scores are:
   - **Validity:** error and warning counts, the codes raised, and `valid` (no error). A model
     that `export` cannot load scores zero on every claim class.
   - **Agreement:** precision, recall and F1 over typed claims extracted from each model, per
     class and micro-averaged:

     | Class | Claim |
     |---|---|
     | `element` | (type, key) for every element except `Package`/`Namespace` |
     | `feature` | (owner key, feature name), from a `features:` entry or from a usage element owned by a non-package element |
     | `relation` | (subject, field, target), for `supertype`, `typedBy`, `subsets`, `redefines`, `satisfies`, `verifies`, `derivedFrom`, `refines`, `allocatedTo`, `allocatedFrom`, and a feature's `type` |
     | `connection` | (from, to), from `connections:` in its `from`/`to` or `ends[].binds` form |
     | `value` | (owner key, feature, value, unit), for a feature that has a `value:` or `default:` |

     An element's key is its `id` when it has one, and otherwise its name. A name is matched
     after normalisation (lower case, letters and digits only), and a reference after taking
     its last `::` segment. Package placement is not scored: where a model puts an element is a
     matter of style, not of meaning.
   - **`validF1`:** the micro F1 when the model is valid, and otherwise 0. This is the headline
     number.

   Matching is exact on normalised keys, with no language-model judge. Scores are therefore
   deterministic and free to compute. They are also stricter than SysMEval: a model that
   renames an element loses its claims. A write-up comparing against SysMBench must say so.

3. **The baseline is a harness the owner runs.** `bench/run.py` builds each task's prompt from
   `syscribe --agent-instructions` and the task body. It passes the prompt to a command the user
   supplies (`--agent-cmd`), which writes the model into a fresh output directory, and then
   scores the result. `--reference-as-output` copies each reference into the output directory
   instead, which checks the harness end to end without calling a model (every task then scores
   F1 = 1.0). Results go under `bench/results/<run>/` as `scores.json` and `summary.md`. The
   write-up, `docs/research/authoring-benchmark.md`, is completed once the owner has run the
   baseline.

## Consequences

- The binary is unchanged: no new command, no new validation code, and no change to the TVR.
- A new Syscribe field or type needs no scorer change unless it is a new kind of link. A link the
  scorer does not know is simply not scored, and the write-up lists which fields are scored.
- The EPL-2.0 material is kept in one folder with its own licence and is never mixed with the
  project's own tasks.
- The numbers cannot be compared directly with SysMBench's, because the matching differs (exact
  against LLM-judged) and so do the tasks. The write-up reports both task sets separately.
- The tests are under `bench/tests/` (Python `unittest`). Those of the scorer use small inline
  models. Those of the harness run on the real task folders, so every reference model is
  checked whenever the tests run.

## Addendum (2026-12-16): natural tier, name alignment, isolated agent

The first baseline showed three things the decision above did not cover. The owner asked for
the benchmark to be made harder.

4. **Two description tiers.** The explicit descriptions name every identifier and spell out
   every typing and link, so a run measures transcription: both models scored about 0.98. Every
   task therefore also has a `natural.md`, written as a requirements brief with no backticks
   and no modelling vocabulary. Only the stable ids stay verbatim. `run.py --tier` chooses the
   tier. The natural tier measures modelling judgement as well as the format.
5. **Name alignment in the scorer.** On the natural tier a model chooses its own names. Exact
   matching would score `baySensor` against `sensor` as two misses, and every claim that
   mentions the name would go with them. `bench/align.py` pairs generated names with reference
   names one-to-one before comparison (word-set similarity of at least 0.5, stable ids never
   paired). The strict, unaligned scores are always reported beside the aligned ones. Equivalent
   forms also score alike:
   - an owned usage file and a `features:` entry;
   - the three allocation forms;
   - `type: X` and `type: Port` + `typedBy: X`;
   - an untyped value and its implied scalar type.
6. **The agent must not see the references.** In the first runs, agents searching the
   repository for syntax examples found their own task's reference. `bench/agents/claude-code.sh`
   isolates the agent: `syscribe` is copied out of the repository, the file tools are denied the
   repository, and every tool call is logged. `run.py` flags a task as `contaminated` when its
   log names a task folder. `run.py --rescore` re-scores saved outputs after a scorer change.

## Addendum (2026-12-16): SysML v2 control arm

7. **A SysML v2 control arm isolates the format.** The baseline differs from SysMBench in tasks,
   models, agent loop and matching, so it cannot say whether the format is easier than SysML v2.
   `run.py --arm sysml` gives the same agent the same prompt and description, but it writes the
   structure and behaviour as SysML v2 text in a `sysml/` directory marked `sysmlSubmodel: true`.
   Syscribe reads that text, and the same scorer scores it. Only `Requirement`, `TestCase` and
   `ADR`, which have no SysML v2 form here, stay Markdown. This is how a project mixes the two
   (`docs/model-guide/sysmlv2-submodel.md`). A task that writes a structural element as Markdown
   is flagged (`markdownStructure`), because it would score the Markdown format.
   The SysML v2 reader does not keep everything: on the five EPL tasks, the upstream SysML they
   were ported from scores about 0.79 (`bench/sysml_ceiling.py`). That ceiling is reported
   beside the arm, so a loss in the reader is not read as a loss in the format.
