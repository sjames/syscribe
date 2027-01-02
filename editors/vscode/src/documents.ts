import type { DocumentSelector } from "vscode-languageclient/node";

/**
 * The documents the language client serves: Markdown model files, and the SysML v2 / KerML text of a
 * `sysmlSubmodel: true` package (GH #645). The SysML files are selected by file name, not by a
 * language id: VS Code knows no `sysml` language unless another extension contributes one, and this
 * extension must work with or without such an extension installed.
 *
 * The server answers with nothing for a file outside the loaded model root, so a broad selector is
 * safe in a workspace that mixes model files with other documents.
 */
export const DOCUMENT_SELECTOR: DocumentSelector = [
  { scheme: "file", language: "markdown" },
  { scheme: "file", pattern: "**/*.sysml" },
  { scheme: "file", pattern: "**/*.kerml" },
];

/**
 * The files whose change on disk makes the server reload the model (REQ-TRS-LSP-007): every file
 * kind the model is read from.
 */
export const WATCHED_FILES = "**/*.{md,sysml,kerml}";
