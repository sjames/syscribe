# Benchmark run `sonnet-5-5-v2`

- Agent: `bench/agents/claude-code.sh claude-sonnet-5-5`
- syscribe 0.66.0
- Tier: explicit; arm: syscribe; scoring: aligned names (strict F1 in its own column)

| Group | Tasks | Mean validF1 | Mean F1 | Mean strict F1 | Valid fraction |
|---|---|---|---|---|---|
| **all** | 17 | 0.981 | 0.981 | 0.981 | 1.000 |
| set: tasks | 12 | 0.997 | 0.997 | 0.997 | 1.000 |
| set: tasks-epl | 5 | 0.942 | 0.942 | 0.942 | 1.000 |
| domain: Aerospace | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Building Services | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Embedded Device | 2 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Energy Materials | 1 | 0.958 | 0.958 | 0.958 | 1.000 |
| domain: Fault Diagnosis | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Information Management | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Medical Health | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Network Communication | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Photography Technique | 2 | 0.885 | 0.885 | 0.885 | 1.000 |
| domain: Vehicle Traffic | 6 | 0.990 | 0.990 | 0.990 | 1.000 |
| difficulty: 1 | 2 | 1.000 | 1.000 | 1.000 | 1.000 |
| difficulty: 2 | 4 | 0.942 | 0.942 | 0.942 | 1.000 |
| difficulty: 3 | 4 | 0.990 | 0.990 | 0.990 | 1.000 |
| difficulty: 4 | 4 | 1.000 | 1.000 | 1.000 | 1.000 |
| difficulty: 5 | 3 | 0.981 | 0.981 | 0.981 | 1.000 |

| Task | Set | validF1 | F1 | Errors | Agent |
|---|---|---|---|---|---|
| BENCH-001 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-002 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-003 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-004 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-005 | tasks | 0.958 | 0.958 | 0 | exit 0 |
| BENCH-006 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-007 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-008 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-009 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-010 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-011 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-012 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-001 | tasks-epl | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-002 | tasks-epl | 0.769 | 0.769 | 0 | exit 0 |
| BENCH-EPL-003 | tasks-epl | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-004 | tasks-epl | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-005 | tasks-epl | 0.942 | 0.942 | 0 | exit 0 |
