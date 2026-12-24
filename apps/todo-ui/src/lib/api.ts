// Typen und Aufrufe des Rust-Backends (src-tauri/src/lib.rs, todo-core mit Feature serde).
import { invoke } from "@tauri-apps/api/core";

export type ISODate = string; // JJJJ-MM-TT

export interface Task {
  done: boolean;
  priority: string | null;
  completed: ISODate | null;
  created: ISODate | null;
  body: string;
  projects: string[];
  contexts: string[];
  due: ISODate | null;
  pri_tag: string | null;
}

export interface Entry {
  num: number | null;
  task: Task;
}

export interface Listing {
  entries: Entry[];
  total: number;
  done_in_todo: number;
}

export interface Agenda {
  overdue: Entry[];
  days: [ISODate, Entry[]][];
  open_total: number;
  done_in_todo: number;
}

export type Change =
  | { type: "Added"; data: { num: number; raw: string } }
  | { type: "Edited"; data: { num: number; raw: string } }
  | { type: "Done"; data: [number, string | null][] }
  | { type: "Deleted"; data: number[] }
  | { type: "Undone"; data: string };

export interface HelpRow {
  name: string;
  aliases: string[];
  usage: string;
  summary: string;
}

export type Output =
  | { type: "Nothing" }
  | { type: "Quit" }
  | { type: "Changed"; data: Change }
  | { type: "Listing"; data: Listing }
  | { type: "Agenda"; data: Agenda }
  | { type: "Tags"; data: { kind: "Projects" | "Contexts"; rows: [string, number][] } }
  | { type: "Archived"; data: { tasks: number; blanks: number; listing: Listing } }
  | { type: "HelpOverview"; data: HelpRow[] }
  | { type: "HelpCommand"; data: { name: string; text: string } }
  | { type: "Info"; data: string };

export type Question =
  | { type: "Confirm"; data: { preview: [number, string][]; question: string } }
  | { type: "Edit"; data: { initial: string } };

export type Reply = { type: "Done"; data: Output } | { type: "Ask"; data: Question };

export interface Answers {
  confirm?: boolean | null;
  edit?: string | null | undefined;
}

export type Theme = "System" | "Hell" | "Dunkel";

export interface Info {
  needs_setup: boolean;
  file: string | null;
  file_exists: boolean;
  source: "Env" | "Config" | "Home" | null;
  config_path: string | null;
  start_view: "Agenda" | "Ls" | "None";
  app: { theme: Theme; font_size: number };
  today: ISODate;
  active_project: string | null;
  version: string;
  warnings: string[];
}

export interface LinePreview {
  raw: string;
  task: Task;
  /** Meldung, die das Speichern ergäbe – angezeigt wird sie erst bei Enter */
  error: string | null;
  /** due: steht da, ist aber (noch) kein gültiges Datum */
  due_invalid: boolean;
  /** Beim Erfassen: aktives Projekt, das angehängt würde */
  project_added: string | null;
}

export interface HelpEntry {
  name: string;
  aliases: string[];
  usage: string;
  summary: string;
  text: string;
  examples: string[];
}

export interface SettingRow {
  key: string;
  value: unknown;
  source: string;
}

/** Answers → Rust: `edit` ist Option<Option<String>>; undefined = keine Antwort, null = abgebrochen. */
function answersArg(a?: Answers) {
  if (!a) return null;
  const out: Record<string, unknown> = {};
  if (a.confirm !== undefined) out.confirm = a.confirm;
  if ("edit" in a) out.edit = a.edit;
  return out;
}

export const api = {
  init: () => invoke<Info>("init"),
  setupFile: (path: string) => invoke<Info>("setup_file", { path }),
  completePath: (prefix: string) => invoke<string[]>("complete_path", { prefix }),
  run: (line: string, answers?: Answers) => invoke<Reply>("run", { line, answers: answersArg(answers) }),
  agenda: (filter: string) => invoke<Agenda>("agenda", { filter }),
  list: (filter: string) => invoke<Listing>("list", { filter }),
  tags: (kind: "Projects" | "Contexts") => invoke<[string, number][]>("tags", { kind }),
  month: (year: number, month: number) => invoke<[ISODate, number][]>("month", { year, month }),
  preview: (raw: string) => invoke<LinePreview>("preview", { raw }),
  previewAdd: (text: string) => invoke<LinePreview>("preview_add", { text }),
  help: () => invoke<HelpEntry[]>("help"),
  line: (num: number) => invoke<string>("line", { num }),
  resolveDue: (value: string) => invoke<ISODate | null>("resolve_due", { value }),
  sessionInfo: () => invoke<{ today: ISODate; active_project: string | null; file: string }>("session_info"),
  settings: () => invoke<SettingRow[]>("settings"),
  setSetting: (key: string, value: unknown | null) => invoke<Info>("set_setting", { key, value }),
  /** Liefert den Pfad einer zweiten, einzeln installierten CLI */
  setCli: (on: boolean) => invoke<string | null>("set_cli", { on }),
  reloadConfig: () => invoke<Info>("reload_config"),
  configFile: () => invoke<string>("config_file"),
};
