# Benchmark run `haiku-5-5-v2`

- Agent: `bench/agents/claude-code.sh claude-haiku-5-5`
- syscribe 0.66.0
- Tier: explicit; arm: syscribe; scoring: aligned names (strict F1 in its own column)

| Group | Tasks | Mean validF1 | Mean F1 | Mean strict F1 | Valid fraction |
|---|---|---|---|---|---|
| **all** | 17 | 0.984 | 0.984 | 0.984 | 1.000 |
| set: tasks | 12 | 0.996 | 0.996 | 0.996 | 1.000 |
| set: tasks-epl | 5 | 0.956 | 0.956 | 0.956 | 1.000 |
| domain: Aerospace | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Building Services | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Embedded Device | 2 | 0.951 | 0.951 | 0.951 | 1.000 |
| domain: Energy Materials | 1 | 0.957 | 0.957 | 0.957 | 1.000 |
| domain: Fault Diagnosis | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Information Management | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Medical Health | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Network Communication | 1 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Photography Technique | 2 | 1.000 | 1.000 | 1.000 | 1.000 |
| domain: Vehicle Traffic | 6 | 0.980 | 0.980 | 0.980 | 1.000 |
| difficulty: 1 | 2 | 1.000 | 1.000 | 1.000 | 1.000 |
| difficulty: 2 | 4 | 1.000 | 1.000 | 1.000 | 1.000 |
| difficulty: 3 | 4 | 0.965 | 0.965 | 0.965 | 1.000 |
| difficulty: 4 | 4 | 1.000 | 1.000 | 1.000 | 1.000 |
| difficulty: 5 | 3 | 0.959 | 0.959 | 0.959 | 1.000 |

| Task | Set | validF1 | F1 | Errors | Agent |
|---|---|---|---|---|---|
| BENCH-001 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-002 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-003 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-004 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-005 | tasks | 0.957 | 0.957 | 0 | exit 0 |
| BENCH-006 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-007 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-008 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-009 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-010 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-011 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-012 | tasks | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-001 | tasks-epl | 0.902 | 0.902 | 0 | exit 0 |
| BENCH-EPL-002 | tasks-epl | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-003 | tasks-epl | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-004 | tasks-epl | 1.000 | 1.000 | 0 | exit 0 |
| BENCH-EPL-005 | tasks-epl | 0.877 | 0.877 | 0 | exit 0 |
