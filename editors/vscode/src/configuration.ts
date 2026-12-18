// The selected product configuration (`syscribe.configuration`, GH #383) as the status bar and the
// configuration picker show it. Pure functions over the result of the server's standard
// `workspace/executeCommand` `syscribe.validateAllConfigurations` — no custom protocol — so they are
// unit-tested without a VS Code host.

/** One row of `syscribe validate --all-configs --json`. */
export interface ConfigurationRow {
  configuration: string;
  errors?: number;
  warnings?: number;
  gated?: number;
  result?: string;
}

/** The result of `syscribe.validateAllConfigurations`. */
export interface AllConfigurations {
  configurations: ConfigurationRow[];
  result: string;
  summary: string;
}

/** What the status bar and the picker call "no configuration selected". */
export const WHOLE_MODEL = "whole model";

/** The status-bar text for the setting's value. */
export function statusBarText(selected: string): string {
  return `$(versions) ${selected.trim() || WHOLE_MODEL}`;
}

/** The status-bar tooltip for the setting's value. */
export function statusBarTooltip(selected: string): string {
  const shown = selected.trim();
  return shown
    ? `Syscribe: diagnostics, hover and lenses are those of configuration ${shown}. Click to choose another.`
    : "Syscribe: diagnostics are those of the whole (150%) model. Click to choose a configuration.";
}

/** An entry of the configuration picker; `value` is what `syscribe.configuration` is set to. */
export interface PickItem {
  label: string;
  description: string;
  detail?: string;
  value: string;
}

function counts(row: ConfigurationRow): string {
  const e = row.errors ?? 0;
  const w = row.warnings ?? 0;
  const g = row.gated ?? 0;
  return `${e} error${e === 1 ? "" : "s"}, ${w} warning${w === 1 ? "" : "s"}${g > 0 ? `, ${g} gated` : ""}`;
}

/** The picker's entries: the whole model first, then each Configuration with its validation result. */
export function pickItems(result: AllConfigurations, selected: string): PickItem[] {
  const current = selected.trim();
  const mark = (v: string) => (v === current ? " (selected)" : "");
  const items: PickItem[] = [
    { label: WHOLE_MODEL, description: `every element, no projection${mark("")}`, value: "" },
  ];
  for (const row of result.configurations ?? []) {
    items.push({
      label: row.configuration,
      description: `${row.result ?? "?"}${mark(row.configuration)}`,
      detail: counts(row),
      value: row.configuration,
    });
  }
  return items;
}

/** The lines the "Validate all configurations" command writes to the output channel. */
export function summaryLines(result: AllConfigurations): string[] {
  const rows = (result.configurations ?? []).map((r) => `  ${r.configuration}: ${r.result ?? "?"} (${counts(r)})`);
  return ["Syscribe: validate --all-configs", ...rows, result.summary];
}
