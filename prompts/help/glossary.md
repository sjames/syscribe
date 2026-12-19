# glossary — the project's defined terms, where they are used, and what to define next

## SYNOPSIS
    syscribe -m <root> glossary [list | show <term> | uses <term> | candidates] [--json]

## DESCRIPTION
The glossary is every `Term` element of the model (GH #586, `ADR-SYS-REQLINT-001`), plus the
Terms of `[repos]` peers mounted with `repoImports:`. A Term is written one per file
(`type: Term`, id `TERM-*`, the definition in the body) or many to a sheet (`type: Glossary`
with a flat `terms:` list, each entry `{name, definition, id?, synonyms?, acronym?, avoid?,
status?, replacedBy?}`), which the walker explodes into ordinary Terms. Both forms mix.

A term is referenced by its plain words, no markup: every occurrence of its name, a synonym or
its acronym (case-insensitive, whole words, a trailing s/es accepted) quietens the requirement
lint there (`W110`, `W111`, `W115`, `W116`, see `syscribe help req-lint`). A word under a Term's
`avoid:` is `W117`, naming the preferred term. Read-only.

    list          every term: id, name, acronym, synonyms, avoid, status (the default)
    show <term>   one term by name, synonym, acronym, id or an avoided word, with its definition
    uses <term>   the requirements whose normative text uses the term, with file:line:col
    candidates    the bootstrap of a first glossary: the undefined acronyms and the vague words
                  the lint flags, with counts and the requirements using them

## OPTIONS
    --json        machine-readable output (the MCP `glossary` tool returns the same shapes)

## FINDINGS
    E130  a malformed Term: no name, an empty definition, synonyms:/avoid: not a list of
          strings, an acronym: that is not one word, a bad status, a replacedBy: that names no
          Term; a Glossary entry with no name
    E131  a word defined twice: two Terms share a name, synonym or acronym, or a word is one
          Term's and another's avoid:

## EXAMPLES
    syscribe -m examples/requirement-lint/model glossary
    syscribe -m examples/requirement-lint/model glossary candidates
    syscribe -m examples/requirement-lint/model glossary show MPPT
    syscribe -m examples/requirement-lint/model glossary uses "normal band" --json
    syscribe template Term
    syscribe template Glossary

## SEE ALSO
    syscribe help req-lint, syscribe help Term, syscribe help Glossary, docs/model-guide/requirement-lint.md
