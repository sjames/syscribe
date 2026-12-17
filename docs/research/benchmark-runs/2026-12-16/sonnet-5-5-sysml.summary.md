# Benchmark run `sonnet-5-5-sysml`

- Agent: `bench/agents/claude-code.sh claude-sonnet-5-5`
- syscribe 0.66.0
- Tier: natural; arm: sysml; scoring: aligned names (strict F1 in its own column)

| Group | Tasks | Mean validF1 | Mean F1 | Mean strict F1 | Valid fraction |
|---|---|---|---|---|---|
| **all** | 17 | 0.691 | 0.691 | 0.618 | 1.000 |
| set: tasks | 12 | 0.648 | 0.648 | 0.573 | 1.000 |
| set: tasks-epl | 5 | 0.794 | 0.794 | 0.727 | 1.000 |
| domain: Aerospace | 1 | 0.528 | 0.528 | 0.463 | 1.000 |
| domain: Building Services | 1 | 0.905 | 0.905 | 0.905 | 1.000 |
| domain: Embedded Device | 2 | 0.685 | 0.685 | 0.495 | 1.000 |
| domain: Energy Materials | 1 | 0.826 | 0.826 | 0.783 | 1.000 |
| domain: Fault Diagnosis | 1 | 0.417 | 0.417 | 0.417 | 1.000 |
| domain: Information Management | 1 | 0.763 | 0.763 | 0.579 | 1.000 |
| domain: Medical Health | 1 | 0.465 | 0.465 | 0.310 | 1.000 |
| domain: Network Communication | 1 | 0.774 | 0.774 | 0.774 | 1.000 |
| domain: Photography Technique | 2 | 0.747 | 0.747 | 0.747 | 1.000 |
| domain: Vehicle Traffic | 6 | 0.700 | 0.700 | 0.632 | 1.000 |
| difficulty: 1 | 2 | 0.602 | 0.602 | 0.563 | 1.000 |
| difficulty: 2 | 4 | 0.794 | 0.794 | 0.706 | 1.000 |
| difficulty: 3 | 4 | 0.660 | 0.660 | 0.566 | 1.000 |
| difficulty: 4 | 4 | 0.672 | 0.672 | 0.599 | 1.000 |
| difficulty: 5 | 3 | 0.678 | 0.678 | 0.632 | 1.000 |

| Task | Set | validF1 | F1 | Errors | Agent |
|---|---|---|---|---|---|
| BENCH-001 | tasks | 0.346 | 0.346 | 0 | exit 0 |
| BENCH-002 | tasks | 0.857 | 0.857 | 0 | exit 0 |
| BENCH-003 | tasks | 0.848 | 0.848 | 0 | exit 0 |
| BENCH-004 | tasks | 0.763 | 0.763 | 0 | exit 0 |
| BENCH-005 | tasks | 0.826 | 0.826 | 0 | exit 0 |
| BENCH-006 | tasks | 0.774 | 0.774 | 0 | exit 0 |
| BENCH-007 | tasks | 0.417 | 0.417 | 0 | exit 0 |
| BENCH-008 | tasks | 0.571 | 0.571 | 0 | exit 0 |
| BENCH-009 | tasks | 0.465 | 0.465 | 0 | exit 0 |
| BENCH-010 | tasks | 0.746 | 0.746 | 0 | exit 0 |
| BENCH-011 | tasks | 0.528 | 0.528 | 0 | exit 0 |
| BENCH-012 | tasks | 0.633 | 0.633 | 0 | exit 0 |
| BENCH-EPL-001 | tasks-epl | 0.625 | 0.625 | 0 | exit 0 |
| BENCH-EPL-002 | tasks-epl | 0.636 | 0.636 | 0 | exit 0 |
| BENCH-EPL-003 | tasks-epl | 0.931 | 0.931 | 0 | exit 0 |
| BENCH-EPL-004 | tasks-epl | 0.905 | 0.905 | 0 | exit 0 |
| BENCH-EPL-005 | tasks-epl | 0.872 | 0.872 | 0 | exit 0 |
