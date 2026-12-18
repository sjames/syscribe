import * as assert from "assert";
import { pickItems, statusBarText, statusBarTooltip, summaryLines, WHOLE_MODEL, AllConfigurations } from "../../configuration";

// The shape of `syscribe.validateAllConfigurations` (rows of `validate --all-configs --json`).
const RESULT: AllConfigurations = {
  configurations: [
    { configuration: "CONF-FX-001", errors: 0, warnings: 20, gated: 0, result: "pass" },
    { configuration: "CONF-FX-002", errors: 1, warnings: 1, gated: 2, result: "error" },
  ],
  result: "error",
  summary: "2 configuration(s): 1 pass, 0 gate, 1 error — FAIL",
};

suite("configuration", () => {
  test("the status bar shows the selected configuration, or the whole model", () => {
    assert.strictEqual(statusBarText("CONF-FX-001"), "$(versions) CONF-FX-001");
    assert.strictEqual(statusBarText(""), `$(versions) ${WHOLE_MODEL}`);
    assert.strictEqual(statusBarText("  "), `$(versions) ${WHOLE_MODEL}`);
    assert.ok(statusBarTooltip("CONF-FX-001").includes("CONF-FX-001"));
    assert.ok(statusBarTooltip("").includes("whole"));
  });

  test("the picker lists the whole model, then every configuration with its result", () => {
    const items = pickItems(RESULT, "CONF-FX-002");
    assert.deepStrictEqual(
      items.map((i) => i.value),
      ["", "CONF-FX-001", "CONF-FX-002"],
    );
    assert.strictEqual(items[0].label, WHOLE_MODEL);
    assert.strictEqual(items[1].description, "pass");
    assert.strictEqual(items[1].detail, "0 errors, 20 warnings");
    assert.strictEqual(items[2].description, "error (selected)");
    assert.strictEqual(items[2].detail, "1 error, 1 warning, 2 gated");
    assert.ok(pickItems(RESULT, "")[0].description.endsWith("(selected)"));
  });

  test("the summary lists every row and ends with the summary line", () => {
    const lines = summaryLines(RESULT);
    assert.strictEqual(lines.length, 4);
    assert.strictEqual(lines[1], "  CONF-FX-001: pass (0 errors, 20 warnings)");
    assert.strictEqual(lines[3], RESULT.summary);
  });
});
