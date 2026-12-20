# Evidence transfer across variants

Two products of one line: `CONF-ET-CAM` has the camera feature, `CONF-ET-BASE` does not. The brake
controller and its timing test (`TC-ET-001`) are the same in both. A run on the camera product can
therefore speak for the base product, provided syscribe can show that what the test depends on is
identical in both. See `docs/model-guide/evidence-transfer.md` and `syscribe help results`
("EVIDENCE TRANSFER"); decided in `ADR-SYS-EVXFER-001`.

`model/.syscribe.toml` turns it on with `[results] transfer = "credit"`.

```bash
cd examples/evidence-transfer
syscribe -m model ingest-results --format records --config CONF-ET-CAM cam.json
syscribe -m model trace REQ-ET-001 --config CONF-ET-BASE
#   | TC-ET-001 [pass, transferred from CONF-ET-CAM] | Brake request timing | L4 | 1 |
syscribe -m model results transfer --config CONF-ET-BASE
#   TC-ET-001 / Request reaches the actuator in time @ TE-ET-HIL-001  [pass] from CONF-ET-CAM  transferred
#   TC-ET-002 / Frames arrive at 30 per second @ TE-ET-HIL-001  [pass] from CONF-ET-CAM  refused: TC-ET-002 is not in CONF-ET-BASE's projection
syscribe -m model matrix
#   | REQ-ET-001 | ✓* | ✓ |      (✓* = passing on transferred evidence, with a footnote naming the source)
```

What to notice:

- The ingest stamps each record with the hash of `TC-ET-001`'s verification slice in `CONF-ET-CAM`: the
  TestCase, `REQ-ET-001`, `Architecture::BrakeController`, the rig `TE-ET-HIL-001` and the build
  variables. The base product's slice hashes the same, so the pass transfers, marked with its source.
- The camera test `TC-ET-002` does not apply to the base product and never transfers.
- `cam.json` carries `provenance.build.commit`: under `credit` a transferred pass without it is shown
  but not credited. Set `transfer = "report"` to see every transferred pass without credit.
- Give `Architecture::BrakeController` a feature that only the camera product has (an inline `features:`
  entry with `appliesWhen: Features::Camera`): the slices now differ, and `results transfer` says
  `refused: slice differs: Architecture::BrakeController differs`. Nothing is left behind; transfer is
  computed on every read.
- Ingest a `fail` of `TC-ET-001` for `CONF-ET-BASE` while the camera product passes: `validate` raises
  `W618`. The two products are identical as far as the model knows, so either the model misses a
  difference or the test is flaky.
- Ingest `cam.json` **without** `--config` (`ADR-SYS-EVXFER-002`): `ingest-results` prints a `notice:` line,
  since this is a product line. While the slices are the same the global pass counts for both products,
  unmarked. Give `Architecture::BrakeController` the camera-only feature as above and the global pass is
  withheld from both: `trace … --config CONF-ET-BASE` shows `[unknown; global pass withheld: slice varies
  (Architecture::BrakeController)]` and `validate` raises `W620`. `results attach --config CONF-ET-CAM
  --dry-run` shows how the stored global evidence would become the camera product's own.
- Do not commit `model/.syscribe/` from trying this out.
