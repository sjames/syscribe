# Syscribe authoring benchmark

Natural-language descriptions of systems with reference Syscribe models, a scorer and a run
harness. They measure how well a language model writes Syscribe (`ADR-SYS-BENCH-001`). The full
description is in [docs/research/authoring-benchmark.md](../docs/research/authoring-benchmark.md).

| Path | What |
|---|---|
| `tasks/` | The project's own tasks (`BENCH-NNN`). Each holds `task.md` (the explicit tier), `natural.md` (the natural tier) and `reference/` |
| `tasks-epl/` | Tasks ported from SysML-v2-Release examples (`BENCH-EPL-NNN`), EPL-2.0; see `LICENSE` and `NOTICE` there |
| `score.py` | `score.py <generated> <reference> [--json] [--strict]`: validity plus claim precision, recall and F1, after name alignment (`align.py`) unless `--strict` |
| `align.py` | One-to-one pairing of generated names with reference names |
| `run.py` | `run.py --agent-cmd '<cmd>' [--tier explicit\|natural] [--arm syscribe\|sysml]`, `--reference-as-output` (dry run), `--rescore <run-dir>`. `--arm sysml` is the SysML v2 control arm: structure and behaviour as SysML v2 text under `sysml/` (`sysmlSubmodel: true`), scored by the same scorer |
| `sysml_ceiling.py` | `sysml_ceiling.py <SysML-v2-Release checkout>`: scores the upstream SysML v2 of each EPL task against its reference, the ceiling of the SysML arm |
| `agents/claude-code.sh` | An isolated Claude Code agent for `--agent-cmd` (give its absolute path: the command runs in the task's output directory). It cannot read the repository, and it logs every tool call |
| `tests/` | `python3 -m unittest discover -s bench/tests` |

The scripts need Python 3 (standard library only) and a built `syscribe`. They find it in
`--syscribe`, `$SYSCRIBE`, the newer of `target/release/` and `target/debug/`, or `PATH`, in that order.

The 2026-12-16 baseline (Haiku 5.5 and Sonnet 5.5, both tiers) is in
`docs/research/benchmark-runs/2026-12-16/` and is discussed in the docs page.
