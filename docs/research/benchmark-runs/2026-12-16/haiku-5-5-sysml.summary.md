# Benchmark run `haiku-5-5-sysml`

- Agent: `bench/agents/claude-code.sh claude-haiku-5-5`
- syscribe 0.66.0
- Tier: natural; arm: sysml; scoring: aligned names (strict F1 in its own column)

| Group | Tasks | Mean validF1 | Mean F1 | Mean strict F1 | Valid fraction |
|---|---|---|---|---|---|
| **all** | 17 | 0.591 | 0.591 | 0.504 | 1.000 |
| set: tasks | 12 | 0.586 | 0.586 | 0.489 | 1.000 |
| set: tasks-epl | 5 | 0.601 | 0.601 | 0.540 | 1.000 |
| domain: Aerospace | 1 | 0.404 | 0.404 | 0.349 | 1.000 |
| domain: Building Services | 1 | 0.800 | 0.800 | 0.800 | 1.000 |
| domain: Embedded Device | 2 | 0.431 | 0.431 | 0.390 | 1.000 |
| domain: Energy Materials | 1 | 0.706 | 0.706 | 0.667 | 1.000 |
| domain: Fault Diagnosis | 1 | 0.449 | 0.449 | 0.427 | 1.000 |
| domain: Information Management | 1 | 0.720 | 0.720 | 0.480 | 1.000 |
| domain: Medical Health | 1 | 0.691 | 0.691 | 0.588 | 1.000 |
| domain: Network Communication | 1 | 0.804 | 0.804 | 0.660 | 1.000 |
| domain: Photography Technique | 2 | 0.665 | 0.665 | 0.601 | 1.000 |
| domain: Vehicle Traffic | 6 | 0.546 | 0.546 | 0.437 | 1.000 |
| difficulty: 1 | 2 | 0.491 | 0.491 | 0.427 | 1.000 |
| difficulty: 2 | 4 | 0.699 | 0.699 | 0.536 | 1.000 |
| difficulty: 3 | 4 | 0.526 | 0.526 | 0.475 | 1.000 |
| difficulty: 4 | 4 | 0.682 | 0.682 | 0.618 | 1.000 |
| difficulty: 5 | 3 | 0.476 | 0.476 | 0.402 | 1.000 |

| Task | Set | validF1 | F1 | Errors | Agent |
|---|---|---|---|---|---|
| BENCH-001 | tasks | 0.174 | 0.174 | 0 | exit 0 |
| BENCH-002 | tasks | 0.808 | 0.808 | 0 | exit 0 |
| BENCH-003 | tasks | 0.657 | 0.657 | 0 | exit 0 |
| BENCH-004 | tasks | 0.720 | 0.720 | 0 | exit 0 |
| BENCH-005 | tasks | 0.706 | 0.706 | 0 | exit 0 |
| BENCH-006 | tasks | 0.804 | 0.804 | 0 | exit 0 |
| BENCH-007 | tasks | 0.449 | 0.449 | 0 | exit 0 |
| BENCH-008 | tasks | 0.522 | 0.522 | 0 | exit 0 |
| BENCH-009 | tasks | 0.691 | 0.691 | 0 | exit 0 |
| BENCH-010 | tasks | 0.715 | 0.715 | 0 | exit 0 |
| BENCH-011 | tasks | 0.404 | 0.404 | 0 | exit 0 |
| BENCH-012 | tasks | 0.384 | 0.384 | 0 | exit 0 |
| BENCH-EPL-001 | tasks-epl | 0.146 | 0.146 | 0 | exit 0 |
| BENCH-EPL-002 | tasks-epl | 0.522 | 0.522 | 0 | exit 0 |
| BENCH-EPL-003 | tasks-epl | 0.897 | 0.897 | 0 | exit 0 |
| BENCH-EPL-004 | tasks-epl | 0.800 | 0.800 | 0 | exit 0 |
| BENCH-EPL-005 | tasks-epl | 0.641 | 0.641 | 0 | exit 0 |
