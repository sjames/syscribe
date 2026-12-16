# Imported Requirements with Overlays: OEM Instrument Cluster

A small, standalone model showing **imported read-only requirements with local
overlays** (`ADR-SYS-OVERLAY-001`, spec §8.24, `syscribe spec import`). An OEM's
instrument-cluster specification arrives as a ReqIF document. It is imported into
`model/Imported/`, whose `_index.md` declares `importedFrom: reqif`: every file
there is a read-only **base file** that only the importer writes. Everything this
model adds to those requirements — status, domain, derivation, product-line
condition, local notes — lives in **overlays** under `model/Overlays/`, written by
`set` and `applies-when`, and merged into the base at load time.

It is a separate model root from this repository's own `model/`, so running it never
affects that model.

## Layout

```
oem-spec.reqif              the OEM document (3 requirements)
oem-spec-v2.reqif           the next issue: OEM-101's text changed (2 s → 1.5 s)
model/
  .syscribe.toml            [overlays] dir = "Overlays" (the default, shown explicitly)
  _index.md
  Imported/                 importedFrom: reqif — base files, never edited by hand
    _index.md
    REQ-OEM-001.md          Display start-up time      (OEM-101)
    REQ-OEM-002.md          Heated display operation   (OEM-102)
    REQ-OEM-003.md          Brightness adaptation      (OEM-103)
  Overlays/Imported/        the local half of each imported requirement
    REQ-OEM-001.md          approved, derivedFrom REQ-STK-001, breakdownAdr ADR-HMI-001, local notes
    REQ-OEM-002.md          appliesWhen: FEAT-HEATED, local notes
    REQ-OEM-003.md          as seeded by the import: draft, reqClass/reqDomain
  Stakeholder/REQ-STK-001.md   native stakeholder requirement REQ-OEM-001 derives from
  Decisions/ADR-HMI-001.md     accepted breakdown ADR
  Features/HeatedDisplay.md    FEAT-HEATED (optional feature)
  Configurations/              CONF-NORDIC (heated display) and CONF-BASE (without)
  Architecture/DisplayController.md   PartDef satisfying REQ-OEM-001
  Tests/TC-HMI-001.md          active L2 TestCase verifying REQ-OEM-001
```

## How it was built

Every file under `Imported/` and `Overlays/` was written by the tool, not by hand
(apart from the overlay bodies, the local notes):

```bash
S=./target/debug/syscribe
M=examples/reqif-overlay/model
$S -m $M import-reqif examples/reqif-overlay/oem-spec.reqif --into Imported --id-prefix REQ-OEM --class system --domain software
$S -m $M applies-when REQ-OEM-002 --set FEAT-HEATED
$S -m $M set REQ-OEM-001 breakdownAdr=ADR-HMI-001
$S -m $M set REQ-OEM-001 derivedFrom.add REQ-STK-001
$S -m $M set REQ-OEM-001 status=approved
```

`import-reqif` created the package with `importedFrom: reqif`, wrote one base file per
object (`type`, `id`, `name`, `extRef`, `origin`, the text) and seeded an overlay for
each, with its `baseHash`. Each `set`/`applies-when` wrote the overlay, never the base.
(`breakdownAdr` is set before `derivedFrom`: `set` refuses an edit that would leave a
`derivedFrom` without a `breakdownAdr`, `E310`.)

## Running it

```bash
cargo build --workspace   # once

# Validates with exit 0 (three advisory warnings: W005 orphans, W007 unused PartDef)
./target/debug/syscribe -m examples/reqif-overlay/model validate

# Both variants: REQ-OEM-002 takes part only in CONF-NORDIC
./target/debug/syscribe -m examples/reqif-overlay/model validate --config CONF-NORDIC
./target/debug/syscribe -m examples/reqif-overlay/model list Requirement --config CONF-BASE

# One merged element: import label and origin, overlay path, per-field origin, local notes
./target/debug/syscribe -m examples/reqif-overlay/model show REQ-OEM-001

# Every overlay and its state (current / stale / unbaselined / dangling …)
./target/debug/syscribe -m examples/reqif-overlay/model overlay list

# The imported requirement takes part in traceability like a native one
./target/debug/syscribe -m examples/reqif-overlay/model trace REQ-STK-001

# The source text is read-only: refused, exit 1
./target/debug/syscribe -m examples/reqif-overlay/model set REQ-OEM-001 name=Mine --dry-run
```

## Re-importing a changed document

Try it on a copy, so the example stays clean (the diff in `overlay show` needs git):

```bash
D=$(mktemp -d) && cp -r examples/reqif-overlay/. $D && cd $D
git init -q && git add -A && git -c user.name=me -c user.email=me@example.invalid commit -qm v1
S=/path/to/syscribe/target/debug/syscribe

$S -m model import-reqif oem-spec-v2.reqif --into Imported --update   # rewrites REQ-OEM-001's base; overlay untouched
$S -m model validate --deny W570          # exit 2: the overlay of REQ-OEM-001 is stale
$S -m model overlay show REQ-OEM-001      # its local fields and the diff of the source text
$S -m model overlay accept REQ-OEM-001    # after re-reviewing the local decisions
$S -m model validate --deny W570          # exit 0
```

`--prune` on a later import deletes the base file of a requirement the source dropped
and leaves its overlay, which then raises `E570` until someone decides what happens to
the local decisions.

## See also

- `syscribe help Overlay`, `syscribe template Overlay`, `syscribe help overlay`, `syscribe help import-reqif`
- `syscribe spec import` (`docs/model-guide/imported-requirements.md`), spec §8.24 and §21.6
- `syscribe explain W570` (and `E570`–`E574`, `W571`, `W572`)
