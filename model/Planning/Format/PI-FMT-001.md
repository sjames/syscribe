---
type: PlanningItem
id: PI-FMT-001
name: "One way to say each thing in a features: entry (GH #559–#563, ADR-SYS-FMT-001)"
status: done
itemType: feature
extRef: ["GH:559", "GH:560", "GH:561", "GH:562", "GH:563"]
achieves: [ADR-SYS-FMT-001]
tags:
  - format
  - agents
questions:
  - id: Q1
    text: 'Accept ADR-SYS-FMT-001 points 2 and 3, which change how existing YAML is read: a same-named features: entry redefines the inherited feature implicitly (GH #560), and type: in a features: entry means the usage kind only, with type: <Type> deprecated and rewritten by a migrate command (GH #561)? Points 1, 4 and 5 are additive and proceed either way.'
    recommended: accept
    answerBy: human
    status: answered
    answer: 'Accepted (owner, 2026-12-17): #560 implicit redefinition by name, with a conflicting restated type as a warning, not an error; #561 type: is the usage kind only, with no migrate command: the repository''s own models are updated directly.'
    answeredAt: 2026-12-17T03:58:33Z
    answeredBy: sjames
evidence:
  - path: repo:crates/syscribe-model/src/redefinition.rs
---

The format changes the authoring benchmark suggested (`docs/research/authoring-benchmark.md`). Points 1, 4 and 5 of `ADR-SYS-FMT-001` are additive and go ahead under their own requirements (GH #559, #562, #563). Points 2 and 3 (GH #560 implicit redefinition by name, GH #561 `type:` as the usage kind) change how existing YAML is read and wait for the owner's answer to Q1.

Done 2026-12-17: point 1 (`REQ-TRS-FMT-001`, inferred value type, GH #559), point 4 (`REQ-TRS-FMT-002`, units; narrowed to near misses because `REQ-TRS-LIB-002` keeps domain units permissive, GH #562) and point 5 (`REQ-TRS-FMT-003`, `E127` messages, GH #563). Points 2 and 3 wait for Q1.

Done 2026-12-17, after the owner's answer to Q1: point 2 (`REQ-TRS-FMT-004`, redefinition by name, conflicting type `W069`, GH #560) and point 3 (`REQ-TRS-FMT-005`, `type:` is the usage kind, `W066`, GH #561; the repository's models rewritten to `typedBy:`).
