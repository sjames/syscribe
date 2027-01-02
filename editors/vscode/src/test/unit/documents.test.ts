import * as assert from "assert";
import { DOCUMENT_SELECTOR, WATCHED_FILES } from "../../documents";

// TC-TRS-LSP-056 (GH #645): the client serves the SysML v2 text of a submodel as well as Markdown.
suite("documents", () => {
  test("the selector covers Markdown, .sysml and .kerml files on disk", () => {
    const filters = DOCUMENT_SELECTOR as Array<{ scheme?: string; language?: string; pattern?: string }>;
    assert.ok(filters.every((f) => f.scheme === "file"));
    assert.ok(filters.some((f) => f.language === "markdown"));
    assert.deepStrictEqual(filters.filter((f) => f.pattern).map((f) => f.pattern).sort(), ["**/*.kerml", "**/*.sysml"]);
    // No language id for SysML: none is contributed by this extension.
    assert.ok(!filters.some((f) => f.language === "sysml"));
  });

  test("a change of any model file kind is watched", () => {
    for (const ext of ["md", "sysml", "kerml"]) {
      assert.ok(WATCHED_FILES.includes(ext), ext);
    }
  });

  test("the extension activates in a workspace with SysML text", () => {
    // eslint-disable-next-line @typescript-eslint/no-var-requires
    const pkg = require("../../../package.json") as { activationEvents: string[] };
    assert.ok(pkg.activationEvents.includes("onLanguage:markdown"));
    assert.ok(pkg.activationEvents.includes("workspaceContains:**/*.sysml"));
  });
});
