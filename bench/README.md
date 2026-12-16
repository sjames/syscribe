# Syscribe authoring benchmark

Natural-language descriptions of systems with reference Syscribe models, a scorer and a run
harness. They measure how well a language model writes Syscribe (`ADR-SYS-BENCH-001`). The full
description is in [docs/research/authoring-benchmark.md](../docs/research/authoring-benchmark.md).

| Path | What |
|---|---|
| `tasks/` | The project's own tasks (`BENCH-NNN`) |
| `tasks-epl/` | Tasks ported from SysML-v2-Release examples (`BENCH-EPL-NNN`), EPL-2.0; see `LICENSE` and `NOTICE` there |
| `score.py` | `score.py <generated> <reference> [--json]`: validity plus claim precision, recall and F1 |
| `run.py` | `run.py --agent-cmd '<cmd>'` or `run.py --reference-as-output` |
| `tests/` | `python3 -m unittest discover -s bench/tests` |

The scripts need Python 3 (standard library only) and a built `syscribe`. They find it in
`--syscribe`, `$SYSCRIBE`, the newer of `target/release/` and `target/debug/`, or `PATH`, in that order.
