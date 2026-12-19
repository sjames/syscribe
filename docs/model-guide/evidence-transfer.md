# Evidence Transfer Across Variants

A product line runs the same test on many products. When the part of the model a test depends on is the
same in two products, a result recorded on one says something about the other. Evidence transfer lets
syscribe report that, and, when you ask it to, count it — without ever presenting a transferred result as
one run on the target.

Decided in `ADR-SYS-EVXFER-001`; requirements `REQ-TRS-EVXFER-001` … `-007`. Worked example:
`examples/evidence-transfer/`.

## Turning it on

```toml
# .syscribe.toml
[results]
transfer = "credit"          # "off" (default) | "report" | "credit"
# transfer_max_asil = "C"    # highest integrity level that may transfer (QM, A, B, C, D)
# transfer_max_sil = 3       # 0 … 4
# transfer_max_dal = "B"     # E, D, C, B, A
```

| Mode | What it does |
|---|---|
| `off` | Nothing changes: every reader is exactly as before. |
| `report` | Transferred verdicts are shown everywhere, marked with their source. A transferred pass earns no coverage credit; a transferred failure counts. |
| `credit` | A transferred pass counts as coverage, if its provenance is complete (below). |

A malformed value is `W619` and the default applies.

## What "the same" means: the verification slice

Results transfer only when they were ingested for a Configuration:

```bash
syscribe -m model ingest-results --format records --config CONF-A rig-run.json
```

At ingest, each record is stamped with `sliceHash`: the hash of its TestCase's **verification slice** in
that Configuration's projection (placeholders bound). The slice is:

1. the TestCase, as projected;
2. every requirement it verifies, and their `derivedFrom` descendants;
3. every element satisfying one of those requirements, with its structure — owned members, `typedBy`,
   `supertype`, `redefines`, `subsets`, `references`, the types of inline usages, allocations and their
   ends, connection ends, and the target of every `{{Elem.attr}}` value reference;
4. the record's `TestEnvironment` and the part definition of its unit;
5. the Configuration's resolved build variables, as a whole.

Each member is hashed like a suspect-link baseline (`suspect::projection_hash`), so editorial fields and
lifecycle status do not count. The members are kept in the sidecar so that a refusal can name the one that
differs. The stamp is taken whatever the mode, so switching transfer on later needs no re-ingest.

A record of CONF-A transfers to CONF-B when CONF-B's slice of the same TestCase, computed now, hashes the
same. Transfer is computed whenever results are read and never written: edit the model so the slices
differ and the transfer disappears on the next read.

## What never transfers

| Refusal | Why |
|---|---|
| no slice recorded | the record was ingested without `--config`, or before this feature |
| a staged Configuration | either side leaves features open, so its projection is not a product |
| not in the projection | the TestCase does not apply to the target |
| `transferable: false` | the TestCase opts out (its outcome depends on something the model does not capture, e.g. calibration data) |
| a direct record | the target has its own result for the same test, scenario, environment, condition and unit; it always wins |
| integrity | a requirement or satisfier in the slice is above `transfer_max_*` (by default ASIL D, SIL 4 and DAL A are refused) |
| slice differs | named by its first differing member, or "the build variables differ" |
| `blocked`, `not-run`, `ignored`, `waived` | they describe one session, or a decision about one product |

Under `credit`, a transferred **pass** also needs `provenance.build.commit`, and `provenance.environment`
when the TestCase or a plan of it in the target has `runsOn:`; without them it is shown, not credited, with
the reason.

A transferred **failure** (`fail`, `flaky`, `inconclusive`) always counts, in `report` and `credit`. When
several Configurations offer a candidate for the same key, the worst verdict is used and every source is
listed.

Results ingested without `--config` are unchanged: they count for every Configuration, as before.

## How it shows

```text
$ syscribe -m model trace REQ-ET-001 --config CONF-ET-BASE
| TC-ET-001 [pass, transferred from CONF-ET-CAM] | Brake request timing | L4 | 1 |
```

- `trace`, `testplan`, `requirement-coverage`: `[pass, transferred from CONF-A]`; without credit,
  `[unknown, transferred pass from CONF-A not credited: <reason>]`.
- `matrix`: the cell state `passing*` (`✓*`), counted as covered, with a footnote naming the source;
  `--json` adds `verdicts.<CONF>: {direct, transferredFrom}`.
- `show <TestCase>`: the verdict per Configuration.
- `results failures`: `<test> @ CONF-B (transferred from CONF-A)`.
- `W615`: a plan member failing on transferred evidence carries the same suffix.
- JSON: `transferredFrom` and `direct: false`.

To see why a record does or does not transfer:

```bash
syscribe -m model results transfer --config CONF-ET-BASE [--test TC-ET-001] [--json]
```

The MCP server offers the same as the read-only tool `results_transfer {config, test?}`.

## Divergence: `W618`

If two Configurations hold their own records for a TestCase with identical slices, and one passes while the
other fails, the model has missed a difference between the products — or the test is not deterministic.
`validate` raises `W618` on the TestCase, naming both. Treat it as a model gap: find what differs, model it
(so the slices differ), or mark the TestCase `transferable: false`. Gate it in CI with `--deny W618`.

## Baselines

A baseline seals model content, never results. With transfer on, the manifest's `readiness` records
`evidenceTransfer: {mode, excluded, transferredVerdicts?, sources?}`, and `baseline create --no-transferred`
takes the readiness counts with transfer off for that release.
