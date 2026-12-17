# Benchmark run `sonnet-5-5-natural`

- Agent: `bench/agents/claude-code.sh claude-sonnet-5-5`
- syscribe 0.66.0
- Tier: natural; arm: syscribe; scoring: aligned names (strict F1 in its own column)

| Group | Tasks | Mean validF1 | Mean F1 | Mean strict F1 | Valid fraction |
|---|---|---|---|---|---|
| **all** | 17 | 0.760 | 0.760 | 0.669 | 1.000 |
| set: tasks | 12 | 0.759 | 0.759 | 0.649 | 1.000 |
| set: tasks-epl | 5 | 0.762 | 0.762 | 0.719 | 1.000 |
| domain: Aerospace | 1 | 0.677 | 0.677 | 0.469 | 1.000 |
| domain: Building Services | 1 | 0.905 | 0.905 | 0.905 | 1.000 |
| domain: Embedded Device | 2 | 0.530 | 0.530 | 0.433 | 1.000 |
| domain: Energy Materials | 1 | 0.958 | 0.958 | 0.917 | 1.000 |
| domain: Fault Diagnosis | 1 | 0.494 | 0.494 | 0.494 | 1.000 |
| domain: Information Management | 1 | 0.722 | 0.722 | 0.528 | 1.000 |
| domain: Medical Health | 1 | 0.820 | 0.820 | 0.639 | 1.000 |
| domain: Network Communication | 1 | 0.830 | 0.830 | 0.830 | 1.000 |
| domain: Photography Technique | 2 | 0.875 | 0.875 | 0.803 | 1.000 |
| domain: Vehicle Traffic | 6 | 0.784 | 0.784 | 0.687 | 1.000 |
| difficulty: 1 | 2 | 0.763 | 0.763 | 0.692 | 1.000 |
| difficulty: 2 | 4 | 0.838 | 0.838 | 0.747 | 1.000 |
| difficulty: 3 | 4 | 0.644 | 0.644 | 0.623 | 1.000 |
| difficulty: 4 | 4 | 0.800 | 0.800 | 0.686 | 1.000 |
| difficulty: 5 | 3 | 0.755 | 0.755 | 0.590 | 1.000 |

| Task | Set | validF1 | F1 | Errors | Agent |
|---|---|---|---|---|---|
| BENCH-001 | tasks | 0.526 | 0.526 | 0 | exit 0 |
| BENCH-002 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-003 | tasks | 0.881 | 0.881 | 0 | exit 0 |
| BENCH-004 | tasks | 0.722 | 0.722 | 0 | exit 0 |
| BENCH-005 | tasks | 0.958 | 0.958 | 0 | exit 0 |
| BENCH-006 | tasks | 0.830 | 0.830 | 0 | exit 0 |
| BENCH-007 | tasks | 0.494 | 0.494 | 0 | exit 0 |
| BENCH-008 | tasks | 0.707 | 0.707 | 0 | exit 0 |
| BENCH-009 | tasks | 0.820 | 0.820 | 0 | exit 0 |
| BENCH-010 | tasks | 0.769 | 0.769 | 0 | exit 0 |
| BENCH-011 | tasks | 0.677 | 0.677 | 0 | exit 0 |
| BENCH-012 | tasks | 0.725 | 0.725 | 0 | exit 0 |
| BENCH-EPL-001 | tasks-epl | 0.292 | 0.292 | 0 | exit 0 |
| BENCH-EPL-002 | tasks-epl | 0.750 | 0.750 | 0 | exit 0 |
| BENCH-EPL-003 | tasks-epl | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-004 | tasks-epl | 0.905 | 0.905 | 0 | exit 0 |
| BENCH-EPL-005 | tasks-epl | 0.864 | 0.864 | 0 | exit 0 |
