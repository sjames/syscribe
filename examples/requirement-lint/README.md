# Requirement lint and glossary — worked example

A small grid-tied photovoltaic inverter for `syscribe req-lint` and `syscribe glossary` (GH #586,
`ADR-SYS-REQLINT-001`). `.syscribe.toml` turns the lint on in `validate`, enables the opt-in
undefined-acronym rule `W116`, and turns `W114` off with a reason.

| Element | Shows |
|---|---|
| `Glossary/TERM-NORMAL-BAND.md` | a `Term` in its own file, with a synonym and an `avoid:` word |
| `Glossary/PowerTerms.md` | a `Glossary` sheet: seven Terms in one file, ids derived from the names |
| `REQ-PV-000`, `REQ-PV-001` | clean: "maximum power point tracking", "PV" and "EN" are defined words |
| `REQ-PV-002` | `earsPattern: state` — `While …, the inverter shall …` |
| `REQ-PV-003` | `earsPattern: event` — `When …, the inverter shall …` |
| `REQ-PV-004` | a waived `W110`: "suitable" is the standard's word, and the waiver says so |
| `REQ-PV-005` | in review with `W110` ("quickly") and `W116` ("LCD"): `validate` warns |
| `REQ-PV-006` | a draft with `W110`, `W111`, `W112`, `W113` ×2, `W115` and `W117`: `req-lint` reports them, `validate` does not (draft) |

```bash
syscribe -m examples/requirement-lint/model req-lint                  # every requirement, drafts included
syscribe -m examples/requirement-lint/model req-lint --show-waived    # also the waived finding, with its reason
syscribe -m examples/requirement-lint/model req-lint --ears           # the EARS class of each obligation sentence
syscribe -m examples/requirement-lint/model validate                  # W110 and W116 on REQ-PV-005 (in review)
syscribe -m examples/requirement-lint/model glossary candidates       # what to define next: LCD, quickly, user-friendly
syscribe -m examples/requirement-lint/model glossary show MPPT
```

To fix `REQ-PV-005`, state the observable property ("within 1 s of the change") and either expand
the acronym once ("liquid-crystal display (LCD)") or add a Term for it to `PowerTerms.md`.
