import * as vscode from "vscode";
import {
  ExecuteCommandRequest,
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
  TransportKind,
} from "vscode-languageclient/node";
import { resolveServerCommand } from "./serverBinary";
import { DOCUMENT_SELECTOR, WATCHED_FILES } from "./documents";
import { AllConfigurations, pickItems, statusBarText, statusBarTooltip, summaryLines } from "./configuration";

let client: LanguageClient | undefined;

/**
 * Show a startup-failure notification without blocking on it. `activate()`
 * must not `await` this: `showErrorMessage` only resolves once a human
 * clicks a button or dismisses it, and in a headless/automated host (or a
 * real user who just ignores the toast) nothing ever does — awaiting it
 * would hang activation indefinitely instead of just failing cleanly.
 */
function reportStartupError(log: vscode.OutputChannel, message: string, settingKey: string): void {
  log.appendLine(message);
  void vscode.window.showErrorMessage(message, "Open Settings", "Show Output").then((choice) => {
    if (choice === "Open Settings") {
      void vscode.commands.executeCommand("workbench.action.openSettings", settingKey);
    } else if (choice === "Show Output") {
      log.show();
    }
  });
}

const START_TIMEOUT_MS = 15000;

/**
 * `client.start()` awaits the LSP `initialize` handshake, which should be
 * near-instant for a local stdio process. It's not supposed to be able to
 * hang, but internal error-recovery paths in the client library can, in
 * practice, leave its own promise unsettled instead of rejecting (observed:
 * a close-handler-triggered `stop()` throwing "client not running" as a
 * *separate* unhandled rejection instead of propagating into `start()`'s
 * promise). Activation must never hang indefinitely on that, so bound it here.
 */
function withStartTimeout<T>(promise: Promise<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error(`timed out after ${START_TIMEOUT_MS}ms waiting for the LSP handshake`)),
      START_TIMEOUT_MS,
    );
    promise.then(
      (v) => {
        clearTimeout(timer);
        resolve(v);
      },
      (e) => {
        clearTimeout(timer);
        reject(e);
      },
    );
  });
}

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  const log = vscode.window.createOutputChannel("Syscribe");
  context.subscriptions.push(log);

  const config = vscode.workspace.getConfiguration("syscribe");
  const modelRoot = config.get<string>("modelRoot", "");

  let serverCommand: string;
  try {
    serverCommand = await resolveServerCommand(context, log);
  } catch (err) {
    reportStartupError(
      log,
      `Syscribe: could not start the language server. ${String(err)}`,
      "syscribe.serverPath",
    );
    return;
  }

  const args = ["lsp"];
  if (modelRoot.trim().length > 0) {
    args.push("-m", modelRoot);
  }

  const workspaceFolder = vscode.workspace.workspaceFolders?.[0];
  const serverOptions: ServerOptions = {
    command: serverCommand,
    args,
    transport: TransportKind.stdio,
    options: { cwd: workspaceFolder?.uri.fsPath },
  };

  // Broad selector (Markdown, and the SysML v2 text of a submodel — GH #645): `syscribe lsp`
  // harmlessly returns empty results/diagnostics for files outside the loaded model root
  // (no model root match, no crash), so this stays safe in a workspace that
  // mixes model files with ordinary docs (README.md, etc.). Scope this to a
  // narrower glob later if that proves noisy in practice.
  const clientOptions: LanguageClientOptions = {
    documentSelector: DOCUMENT_SELECTOR,
    synchronize: {
      // Forwarded to the server as workspace/didChangeWatchedFiles — the
      // trigger for its full-model reload (REQ-TRS-LSP-007).
      fileEvents: vscode.workspace.createFileSystemWatcher(WATCHED_FILES),
    },
    outputChannel: log,
    // Validation of unsaved buffers (GH #382) and the documentation diagnostics link to (GH #386),
    // read once at startup; the selected configuration (GH #383), which also changes live (below).
    initializationOptions: {
      validateOnType: config.get<boolean>("validateOnType", true),
      validateDebounceMs: config.get<number>("validateDebounceMs", 300),
      configuration: config.get<string>("configuration", ""),
      docsBaseUrl: config.get<string>("docsBaseUrl", "https://sjames.github.io/syscribe/"),
    },
  };

  client = new LanguageClient(
    "syscribe",
    "Syscribe Language Server",
    serverOptions,
    clientOptions,
  );

  try {
    await withStartTimeout(client.start());
  } catch (err) {
    // Most commonly: the resolved binary ran but exited immediately (e.g. no
    // discoverable model root — `syscribe lsp` requires one) before completing
    // the LSP handshake. Fail the same clean way as an unresolvable binary
    // rather than letting VS Code surface a raw activation-rejection stack.
    const failedClient = client;
    client = undefined;
    // Best-effort cleanup only on the timeout path — start() may still be
    // retrying internally; swallow any error since we've already given up on it.
    void failedClient.stop().then(undefined, () => undefined);
    reportStartupError(
      log,
      `Syscribe: the language server process did not start correctly (command: "${serverCommand}"). ${String(err)}`,
      "syscribe.modelRoot",
    );
    return;
  }
  context.subscriptions.push({ dispose: () => void client?.stop() });
  registerConfigurationUi(context, log);
  // `syscribe.configuration` applies live: forwarded as workspace/didChangeConfiguration (GH #383).
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (!client || !e.affectsConfiguration("syscribe.configuration")) {
        return;
      }
      const configuration = vscode.workspace.getConfiguration("syscribe").get<string>("configuration", "");
      void client.sendNotification("workspace/didChangeConfiguration", { settings: { syscribe: { configuration } } });
    }),
  );
}

/** The value of `syscribe.configuration`. */
function selectedConfiguration(): string {
  return vscode.workspace.getConfiguration("syscribe").get<string>("configuration", "");
}

/**
 * `syscribe.validateAllConfigurations` through the standard `workspace/executeCommand` (GH #383):
 * the rows of `syscribe validate --all-configs --json`, the worst result and the summary line.
 */
async function validateAllConfigurations(title: string): Promise<AllConfigurations | undefined> {
  const c = client;
  if (!c) {
    void vscode.window.showErrorMessage("Syscribe: the language server is not running.");
    return undefined;
  }
  return vscode.window.withProgress({ location: vscode.ProgressLocation.Window, title }, () =>
    c.sendRequest(ExecuteCommandRequest.type, { command: "syscribe.validateAllConfigurations", arguments: [] }) as Promise<AllConfigurations>,
  );
}

/**
 * The status-bar item for the selected configuration, the picker behind it and the "Validate all
 * configurations" command (GH #383 follow-up). Choosing a configuration updates the setting, which is
 * forwarded to the server as `workspace/didChangeConfiguration`; the server reports standard work-done
 * progress while it recomputes.
 */
function registerConfigurationUi(context: vscode.ExtensionContext, log: vscode.OutputChannel): void {
  const item = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 50);
  item.command = "syscribe.selectConfiguration";
  const refresh = () => {
    const selected = selectedConfiguration();
    item.text = statusBarText(selected);
    item.tooltip = statusBarTooltip(selected);
  };
  refresh();
  item.show();
  context.subscriptions.push(item);
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("syscribe.configuration")) {
        refresh();
      }
    }),
  );

  context.subscriptions.push(
    vscode.commands.registerCommand("syscribe.selectConfiguration", async () => {
      const result = await validateAllConfigurations("Syscribe: reading the configurations");
      if (!result) {
        return;
      }
      const picked = await vscode.window.showQuickPick(pickItems(result, selectedConfiguration()), {
        title: "Syscribe: select the configuration (product) to work on",
        placeHolder: "Diagnostics, hover and lenses follow the selected configuration",
        matchOnDescription: true,
      });
      if (!picked) {
        return;
      }
      const target = vscode.workspace.workspaceFolders ? vscode.ConfigurationTarget.Workspace : vscode.ConfigurationTarget.Global;
      await vscode.workspace.getConfiguration("syscribe").update("configuration", picked.value, target);
    }),
  );

  context.subscriptions.push(
    vscode.commands.registerCommand("syscribe.runValidateAllConfigurations", async () => {
      const result = await validateAllConfigurations("Syscribe: validating all configurations");
      if (!result) {
        return;
      }
      for (const line of summaryLines(result)) {
        log.appendLine(line);
      }
      const show = result.result === "pass" ? vscode.window.showInformationMessage : vscode.window.showWarningMessage;
      void show(`Syscribe: ${result.summary}`, "Show details").then((choice) => {
        if (choice === "Show details") {
          log.show();
        }
      });
    }),
  );
}

export function deactivate(): Thenable<void> | undefined {
  return client?.stop();
}
