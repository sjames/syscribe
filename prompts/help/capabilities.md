# capabilities — what this binary supports, in one call: commands, model-format capability, build

## SYNOPSIS
    syscribe capabilities [--json]
    syscribe -m <root> capabilities [--json]     (also the model's minVersion and requires)

## DESCRIPTION
For a front end that must work against whichever `syscribe` is installed. Needs no model. The JSON
document (`schemaVersion` 1.0) holds the tool `version`, every command with its checked options,
the published JSON contracts with their `schemaVersion` (see `schema`), which optional capabilities are
present (`stagedConfiguration`, `paramsExport`, `variantDiff`, `coverageMatrix`, `environmentMatrix`, …),
the MCP tool names and the custom LSP requests. The same document is returned in the `experimental.syscribe`
field of the LSP `initialize` result. Its schema is `syscribe schema capabilities`.

`modelFormat` lists every model-format capability this build reads (GH #629): what a model can write that an
older release ignores — a field, an element type, a `.syscribe.toml` key or a value form — by name, with
`since` (the first release that reads it), `covers` and `ref`. Before writing a newer field
(`PlanningItem.priority`, `acceptance:`, `{{…}}` in a `features:` value …), check that the name is there, and
list it in the model's `.syscribe.toml`:

    [syscribe]
    requires = ["planningPriority", "planningAcceptance"]

A syscribe without a listed capability refuses the model (exit 1, before reading it, with a did-you-mean for a
misspelt name), and `validate` warns `W329` when the model uses a capability it does not list. The text form
prints the list under `## Model format`; the documentation lists them all with `since` in
`docs/reference/capabilities.md`.

`build` names the build: `commit` (40 hex digits, or `null` when unknown), `dirty`, `release` (no pre-release
and a clean tree) and `source` (`git`, `env`, `cargo-vcs-info`, `archive`, `unknown`). `version` stays the
Cargo version (`0.67.0-dev` between releases); `syscribe --version` prints it with the commit,
`0.67.0-dev+9cf454ce`.

With `-m <root>` the document also carries `modelMinVersion`: the `[syscribe] minVersion` that model declares
(`null` when none), and `modelRequires`: its `[syscribe] requires` list (`null` when none). A model that needs a newer syscribe than this one is refused by every command, so a front
end reads it from the model, not from the version it finds installed.

A `features` capability is `true` when every command it needs exists, so a front end tests the capability it wants rather
than comparing version numbers.

## OPTIONS
    --json    The full document; without it a short summary.

## EXAMPLES
    syscribe capabilities
    syscribe capabilities --json
    syscribe capabilities --json | jq '.modelFormat.planningPriority'
    syscribe -m model/ capabilities --json | jq '.modelRequires'

## SEE ALSO
    schema, version, policy, validate, mcp
