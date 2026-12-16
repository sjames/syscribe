# Benchmark run `haiku-5-5-natural`

- Agent: `bench/agents/claude-code.sh claude-haiku-5-5`
- syscribe 0.66.0
- Tier: natural; scoring: aligned names (strict F1 in its own column)

| Group | Tasks | Mean validF1 | Mean F1 | Mean strict F1 | Valid fraction |
|---|---|---|---|---|---|
| **all** | 17 | 0.637 | 0.637 | 0.538 | 1.000 |
| set: tasks | 12 | 0.648 | 0.648 | 0.529 | 1.000 |
| set: tasks-epl | 5 | 0.611 | 0.611 | 0.562 | 1.000 |
| domain: Aerospace | 1 | 0.660 | 0.660 | 0.460 | 1.000 |
| domain: Building Services | 1 | 0.775 | 0.775 | 0.775 | 1.000 |
| domain: Embedded Device | 2 | 0.487 | 0.487 | 0.264 | 1.000 |
| domain: Energy Materials | 1 | 0.875 | 0.875 | 0.750 | 1.000 |
| domain: Fault Diagnosis | 1 | 0.506 | 0.506 | 0.506 | 1.000 |
| domain: Information Management | 1 | 0.475 | 0.475 | 0.425 | 1.000 |
| domain: Medical Health | 1 | 0.796 | 0.796 | 0.566 | 1.000 |
| domain: Network Communication | 1 | 0.817 | 0.817 | 0.817 | 1.000 |
| domain: Photography Technique | 2 | 0.876 | 0.876 | 0.805 | 1.000 |
| domain: Vehicle Traffic | 6 | 0.532 | 0.532 | 0.453 | 1.000 |
| difficulty: 1 | 2 | 0.634 | 0.634 | 0.563 | 1.000 |
| difficulty: 2 | 4 | 0.733 | 0.733 | 0.664 | 1.000 |
| difficulty: 3 | 4 | 0.599 | 0.599 | 0.528 | 1.000 |
| difficulty: 4 | 4 | 0.689 | 0.689 | 0.541 | 1.000 |
| difficulty: 5 | 3 | 0.491 | 0.491 | 0.365 | 1.000 |

| Task | Set | validF1 | F1 | Errors | Agent |
|---|---|---|---|---|---|
| BENCH-001 | tasks | 0.316 | 0.316 | 0 | exit 0 |
| BENCH-002 | tasks | 0.952 | 0.952 | 0 | exit 0 |
| BENCH-003 | tasks | 0.806 | 0.806 | 0 | exit 0 |
| BENCH-004 | tasks | 0.475 | 0.475 | 0 | exit 0 |
| BENCH-005 | tasks | 0.875 | 0.875 | 0 | exit 0 |
| BENCH-006 | tasks | 0.817 | 0.817 | 0 | exit 0 |
| BENCH-007 | tasks | 0.506 | 0.506 | 0 | exit 0 |
| BENCH-008 | tasks | 0.407 | 0.407 | 0 | exit 0 |
| BENCH-009 | tasks | 0.796 | 0.796 | 0 | exit 0 |
| BENCH-010 | tasks | 0.779 | 0.779 | 0 | exit 0 |
| BENCH-011 | tasks | 0.660 | 0.660 | 0 | exit 0 |
| BENCH-012 | tasks | 0.383 | 0.383 | 0 | exit 0 |
| BENCH-EPL-001 | tasks-epl | 0.196 | 0.196 | 0 | exit 0 |
| BENCH-EPL-002 | tasks-epl | 0.800 | 0.800 | 0 | exit 0 |
| BENCH-EPL-003 | tasks-epl | 0.852 | 0.852 | 0 | exit 0 |
| BENCH-EPL-004 | tasks-epl | 0.775 | 0.775 | 0 | exit 0 |
| BENCH-EPL-005 | tasks-epl | 0.431 | 0.431 | 0 | exit 0 |
