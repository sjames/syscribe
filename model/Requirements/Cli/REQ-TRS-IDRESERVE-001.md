---
type: Requirement
id: REQ-TRS-IDRESERVE-001
name: "next-id can reserve ids so concurrent callers never receive the same one"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: Decisions::MCPServerADR
tags:
  - cli
  - mcp
  - agents
  - authoring
---

`next-id` shall be able to reserve the ids it hands out, so two scripts, CI jobs or agents
that ask for an id before either has written its element never receive the same one (GH #432).

1. {#reserve} `next-id <prefix> --reserve [--count N] [--by <who>]` allocates the next `N`
   (default 1) free ids for the prefix, prints them one per line and records each with its
   owner (`--by`, optional) and an RFC 3339 UTC timestamp. Every later `next-id` for the
   model, reserving or not, skips a reserved id.
2. {#store} Reservations live in `<git common dir>/syscribe/reserved-ids.json`, so every
   worktree of a clone shares them and they are never committed; outside a git repository,
   in `<model root>/.syscribe/reserved-ids.json`. They are kept per model root, keyed by the
   model root's path relative to the repository's top level, because `next-id` numbers one
   model's ids.
3. {#atomic} A read-modify-write of the store holds an exclusive lock on a lock file beside
   it and replaces the store by writing a temporary file and renaming it, so concurrent
   `next-id --reserve` processes never return the same id and a reader never sees a partial
   file.
4. {#release} A reservation ends when an element with that id exists (pruned on every
   `next-id` run), by `next-id --release <id>`, or when it is older than `[ids]
   reservation_ttl` (default `24h`; a number followed by `s`, `m`, `h` or `d`). A malformed
   `reservation_ttl` is reported as `W046` and the default applies.
5. {#list} `next-id --list-reserved [--json]` lists the live reservations of the model: id,
   owner, time and expiry.
6. {#finding} `validate` reports a reservation that has expired with no element of that id as
   the informational `I012`.
7. {#mcp} The MCP `next_id` tool takes `reserve`, `count` and `by` with the same meaning. It never
   writes the model, only the reservation store, so it stays annotated read-only; under
   `mcp --read-only` a call with `reserve` is refused.
