# Benchmark run `haiku-5-5-sysml`

- Agent: `bench/agents/claude-code.sh claude-haiku-5-5`
- syscribe 0.66.0
- Tier: natural; arm: sysml; scoring: aligned names (strict F1 in its own column)

| Group | Tasks | Mean validF1 | Mean F1 | Mean strict F1 | Valid fraction |
|---|---|---|---|---|---|
| **all** | 17 | 0.581 | 0.581 | 0.502 | 1.000 |
| set: tasks | 12 | 0.589 | 0.589 | 0.491 | 1.000 |
| set: tasks-epl | 5 | 0.561 | 0.561 | 0.526 | 1.000 |
| domain: Aerospace | 1 | 0.409 | 0.409 | 0.353 | 1.000 |
| domain: Building Services | 1 | 0.800 | 0.800 | 0.800 | 1.000 |
| domain: Embedded Device | 2 | 0.431 | 0.431 | 0.390 | 1.000 |
| domain: Energy Materials | 1 | 0.711 | 0.711 | 0.667 | 1.000 |
| domain: Fault Diagnosis | 1 | 0.449 | 0.449 | 0.427 | 1.000 |
| domain: Information Management | 1 | 0.720 | 0.720 | 0.480 | 1.000 |
| domain: Medical Health | 1 | 0.691 | 0.691 | 0.588 | 1.000 |
| domain: Network Communication | 1 | 0.804 | 0.804 | 0.660 | 1.000 |
| domain: Photography Technique | 2 | 0.677 | 0.677 | 0.613 | 1.000 |
| domain: Vehicle Traffic | 6 | 0.511 | 0.511 | 0.424 | 1.000 |
| difficulty: 1 | 2 | 0.499 | 0.499 | 0.436 | 1.000 |
| difficulty: 2 | 4 | 0.705 | 0.705 | 0.542 | 1.000 |
| difficulty: 3 | 4 | 0.528 | 0.528 | 0.475 | 1.000 |
| difficulty: 4 | 4 | 0.682 | 0.682 | 0.618 | 1.000 |
| difficulty: 5 | 3 | 0.404 | 0.404 | 0.373 | 1.000 |

| Task | Set | validF1 | F1 | Errors | Agent |
|---|---|---|---|---|---|
| BENCH-001 | tasks | 0.191 | 0.191 | 0 | exit 0 |
| BENCH-002 | tasks | 0.808 | 0.808 | 0 | exit 0 |
| BENCH-003 | tasks | 0.657 | 0.657 | 0 | exit 0 |
| BENCH-004 | tasks | 0.720 | 0.720 | 0 | exit 0 |
| BENCH-005 | tasks | 0.711 | 0.711 | 0 | exit 0 |
| BENCH-006 | tasks | 0.804 | 0.804 | 0 | exit 0 |
| BENCH-007 | tasks | 0.449 | 0.449 | 0 | exit 0 |
| BENCH-008 | tasks | 0.522 | 0.522 | 0 | exit 0 |
| BENCH-009 | tasks | 0.691 | 0.691 | 0 | exit 0 |
| BENCH-010 | tasks | 0.715 | 0.715 | 0 | exit 0 |
| BENCH-011 | tasks | 0.409 | 0.409 | 0 | exit 0 |
| BENCH-012 | tasks | 0.384 | 0.384 | 0 | exit 0 |
| BENCH-EPL-001 | tasks-epl | 0.146 | 0.146 | 0 | exit 0 |
| BENCH-EPL-002 | tasks-epl | 0.545 | 0.545 | 0 | exit 0 |
| BENCH-EPL-003 | tasks-epl | 0.897 | 0.897 | 0 | exit 0 |
| BENCH-EPL-004 | tasks-epl | 0.800 | 0.800 | 0 | exit 0 |
| BENCH-EPL-005 | tasks-epl | 0.418 | 0.418 | 0 | exit 0 |
