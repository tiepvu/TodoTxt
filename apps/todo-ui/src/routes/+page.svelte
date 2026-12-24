<script lang="ts">
  // Desktop-App (SPEC 12): Rahmen, Fokus, Tastatur, Ansichten und Ergebnisse.
  // Jede Änderung läuft als Befehl über api.run – auch Tastenkürzel (SPEC 11).
  import { onMount, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api, type Agenda, type Answers, type Change, type Entry, type Info, type ISODate, type Listing, type Output } from "$lib/api";
  import { addDays, addMonths, diffDays, label, longLabel, MONTHS, monthGrid } from "$lib/dates";
  import TaskRow from "$lib/components/TaskRow.svelte";
  import CommandBar from "$lib/components/CommandBar.svelte";
  import DatePicker from "$lib/components/DatePicker.svelte";
  import Confirm from "$lib/components/Confirm.svelte";
  import Help from "$lib/components/Help.svelte";
  import History from "$lib/components/History.svelte";
  import Settings from "$lib/components/Settings.svelte";
  import Setup from "$lib/components/Setup.svelte";

  type View = "agenda" | "list" | "projects" | "calendar" | "settings";
  type Area = "cmd" | "content" | "filter";
  type Status = { kind: "ok" | "err" | "info" | "filter"; text: string; extra?: string; /** nach Änderungen an Aufgaben: lässt sie sich mit Strg Z zurücknehmen? */ undo?: boolean } | null;

  let info = $state<Info | null>(null);
  let today = $state<ISODate>(new Date().toISOString().slice(0, 10));
  let activeProject = $state<string | null>(null);
  let view = $state<View>("agenda");
  let area = $state<Area>("cmd");
  let status = $state<Status>(null);

  // Daten der Ansichten
  let agenda = $state<Agenda | null>(null);
  let agendaFilter = $state("");
  let listing = $state<Listing | null>(null);
  let filter = $state("");
  let tab = $state<"open" | "soon" | "done">("open");
  let projects = $state<[string, number][]>([]);
  let contexts = $state<[string, number][]>([]);
  let all = $state<Entry[]>([]);
  let calSel = $state<ISODate>(new Date().toISOString().slice(0, 10));
  let monthCounts = $state<Map<ISODate, number>>(new Map());
  let dayTasks = $state<Entry[]>([]);

  // Auswahl und Zustände
  let sel = $state(0);
  let projSel = $state(0);
  let flash = $state<number | null>(null);
  let marked = $state<number | null>(null); // zuletzt markierte Aufgabe (für m im Kalender)
  let cmd = $state("");
  let cmdError = $state(false);
  let edit = $state<{ line: string; num: number; old: string } | null>(null);
  let linePreview = $state<{ mode: "add" | "edit"; parts: { text: string; muted?: boolean }[]; note: string | null } | null>(null);
  let confirm = $state<{ line: string; preview: [number, string][]; question: string; danger: boolean } | null>(null);
  let helpFor = $state<string | null>(null);
  let historyOpen = $state(false);
  let picker = $state<{ start: ISODate; target: "cmd" | number } | null>(null);
  // Kalender ohne Fokus, solange der Cursor in einem due:-Wort steht (SPEC 12.4)
  let dueWord = $state<string | null>(null);
  let dueDismissed = $state<string | null>(null);
  let dueDate = $state<ISODate | null>(null);
  let pendingPri = $state<number | null>(null);
  let log = $state<{ line: string; result: string; ok: boolean }[]>([]);

  let bar = $state<ReturnType<typeof CommandBar>>();
  let content = $state<HTMLDivElement>();
  let filterInput = $state<HTMLInputElement>();
  let settingsView = $state<ReturnType<typeof Settings>>();

  const modal = $derived(!!confirm || helpFor !== null || historyOpen || !!picker || !!info?.needs_setup);

  // ---------- Laden ----------

  const light = matchMedia("(prefers-color-scheme: light)");
  function applyTheme() {
    if (!info) return;
    const t = info.app.theme;
    document.documentElement.dataset.theme = t === "System" ? (light.matches ? "hell" : "dunkel") : t.toLowerCase();
  }

  /** Neue Konfiguration übernehmen. true, wenn dabei die todo.txt gewechselt hat. */
  function applyInfo(i: Info): boolean {
    const switched = !!info?.file && i.file !== info.file;
    info = i;
    today = i.today;
    activeProject = i.active_project;
    applyTheme();
    document.documentElement.style.setProperty("--font-size", `${i.app.font_size}px`);
    if (i.file) getCurrentWindow().setTitle(`todo — ${i.file.replace(/^\/Users\/[^/]+/, "~")}`).catch(() => {});
    if (switched) {
      // Nummern beziehen sich auf die alte Datei: nichts Angefangenes auf die neue anwenden
      if (edit) cmd = "";
      edit = confirm = picker = null;
      marked = flash = pendingPri = null;
      sel = 0;
    }
    return switched;
  }

  async function configChanged() {
    const first = !info;
    const before = info?.warnings.join("\n") ?? "";
    let switched = false;
    try {
      switched = applyInfo(await api.reloadConfig());
    } catch (e) {
      status = { kind: "err", text: `Fehler: ${e}` };
      return;
    }
    if (!info || info.needs_setup) return;
    if (first) return start();
    await refresh();
    const warnings = info.warnings;
    if (warnings.length && warnings.join("\n") !== before) status = { kind: "err", text: `Warnung in config.toml: ${warnings.at(-1)}` };
    else if (switched) status = { kind: "info", text: `Neue Datei geladen: ${info.file}`, extra: "Undo und /use zurückgesetzt" };
    else if (!warnings.length && status?.text.startsWith("Warnung in config.toml")) status = null;
  }

  function listFilter() {
    const t = tab === "soon" ? "due<7d " : tab === "done" ? "status:done " : "";
    return (t + filter).trim();
  }

  async function refresh() {
    if (!info || info.needs_setup) return;
    try {
      const s = await api.sessionInfo();
      today = s.today;
      activeProject = s.active_project;
      [agenda, projects, contexts, all] = await Promise.all([
        api.agenda(agendaFilter).catch(() => api.agenda("")),
        api.tags("Projects"),
        api.tags("Contexts"),
        api.list("status:all *").then((l) => l.entries),
      ]);
      listing = await api.list(listFilter()).catch((e) => {
        // Beim Tippen im Filterfeld sind Zwischenstände wie „due<7“ normal: alte Liste behalten
        if (area !== "filter") status = { kind: "err", text: `Fehler: ${e}` };
        return listing;
      });
      await loadCalendar();
    } catch (e) {
      status = { kind: "err", text: `Fehler: ${e}` };
    }
  }

  async function loadCalendar() {
    const y = Number(calSel.slice(0, 4)),
      m = Number(calSel.slice(5, 7));
    monthCounts = new Map(await api.month(y, m));
    dayTasks = (await api.list(`due=${calSel}`)).entries;
  }

  onMount(() => {
    (async () => {
      try {
        applyInfo(await api.init());
      } catch (e) {
        status = { kind: "err", text: `Fehler: ${e}` };
        return;
      }
      if (info && !info.needs_setup) await start();
    })();
    const un1 = listen("todo-changed", () => refresh());
    // Kurz warten: Editoren schreiben in mehreren Schritten (leeren, schreiben, umbenennen)
    let timer: ReturnType<typeof setTimeout> | undefined;
    const un2 = listen("config-changed", () => {
      clearTimeout(timer);
      timer = setTimeout(configChanged, 250);
    });
    light.addEventListener("change", applyTheme);
    return () => {
      clearTimeout(timer);
      light.removeEventListener("change", applyTheme);
      un1.then((f) => f());
      un2.then((f) => f());
    };
  });

  async function start() {
    calSel = today;
    view = info?.start_view === "Ls" ? "list" : "agenda";
    await refresh();
    if (info && !info.file_exists) status = { kind: "info", text: `${info.file} existiert noch nicht – wird beim ersten Speichern angelegt` };
    if (info?.warnings.length) status = { kind: "err", text: `Warnung in config.toml: ${info.warnings[0]}` };
    focusCmd();
  }

  // ---------- Fokus ----------

  async function focusCmd() {
    area = "cmd";
    await tick();
    bar?.focus();
  }
  async function focusContent() {
    area = "content";
    await tick();
    content?.focus();
  }
  async function focusFilter() {
    if (view !== "list") view = "list";
    area = "filter";
    await tick();
    filterInput?.focus();
  }

  // ---------- Befehle ----------

  function argsOf(line: string, names: string[]) {
    const m = line.trim().match(/^\/(\S+)\s*(.*)$/);
    return m && names.includes(m[1].toLowerCase()) ? m[2] : "";
  }

  function changeText(c: Change): string {
    switch (c.type) {
      case "Added":
        return `+ ${c.data.num} ${c.data.raw}`;
      case "Edited":
        return `~ ${c.data.num} ${c.data.raw}`;
      case "Done":
        return c.data.map(([n, raw]) => (raw ? `✓ ${n} ${raw}` : `${n} ist bereits erledigt`)).join(" · ");
      case "Deleted":
        return `Gelöscht: ${c.data.join(", ")}`;
      case "Undone":
        return `Rückgängig: ${c.data}`;
    }
  }

  function changedNum(c: Change): number | null {
    if (c.type === "Added" || c.type === "Edited") return c.data.num;
    if (c.type === "Done") return c.data.find(([, r]) => r)?.[0] ?? null;
    return null;
  }

  /** Führt eine Zeile aus. Ergebnis: ok, ask (Rückfrage offen) oder err. */
  async function exec(line: string, answers?: Answers): Promise<"ok" | "ask" | "err"> {
    cmdError = false;
    try {
      const reply = await api.run(line, answers);
      if (reply.type === "Ask") {
        const q = reply.data;
        if (q.type === "Confirm") {
          const del = /^\/del\b/i.test(line.trim());
          confirm = { line, preview: q.data.preview, question: q.data.question.replace(/\s*\[j\/N\]\s*$/, ""), danger: del };
        } else {
          const num = Number(argsOf(line, ["edit", "e"]));
          edit = { line, num, old: q.data.initial };
          cmd = q.data.initial;
          marked = num;
          await focusCmd();
        }
        return "ask";
      }
      const text = await handle(reply.data, line, typeof answers?.edit === "string" ? answers.edit : line);
      log = [...log.slice(-49), { line, result: text, ok: true }];
      return "ok";
    } catch (e) {
      status = { kind: "err", text: `Fehler: ${e}`, extra: "Die Eingabe bleibt stehen – korrigieren und erneut Enter" };
      cmdError = area === "cmd";
      log = [...log.slice(-49), { line, result: `Fehler: ${e}`, ok: false }];
      return "err";
    }
  }

  async function handle(out: Output, line: string, source = line): Promise<string> {
    switch (out.type) {
      case "Nothing":
        return "";
      case "Quit":
        getCurrentWindow().close();
        return "";
      case "Info":
        status = { kind: "info", text: out.data };
        await refresh();
        return out.data;
      case "Changed": {
        const text = changeText(out.data);
        const rel = relativeDue(source);
        const extra = (out.data.type === "Added" || out.data.type === "Edited") && rel ? `aus due:${rel}` : "";
        status = { kind: "ok", text, extra, undo: true };
        flash = changedNum(out.data);
        setTimeout(() => (flash = null), 1800);
        await refresh();
        selectNum(flash);
        return text;
      }
      case "Listing": {
        view = "list";
        tab = "open";
        filter = argsOf(line, ["ls", "l"]);
        await refresh();
        const l = listing ?? out.data;
        status = { kind: "filter", text: `${l.entries.length} von ${l.total} Aufgaben`, extra: footerExtra(l.done_in_todo, filter) };
        sel = 0;
        await focusContent();
        return status.text;
      }
      case "Agenda":
        view = "agenda";
        agendaFilter = argsOf(line, ["agenda", "ag"]);
        await refresh();
        sel = 0;
        status = null;
        await focusContent();
        return `${agendaCount(out.data)} fällig`;
      case "Tags":
        view = "projects";
        await refresh();
        status = null;
        await focusContent();
        return out.data.rows.map(([n, c]) => `${n} ${c}`).join(" · ");
      case "Archived": {
        view = "list";
        filter = "";
        tab = "open";
        const text = `Archiviert: ${out.data.tasks} nach done.txt, ${out.data.blanks} Leerzeilen entfernt – Nummern haben sich geändert`;
        status = { kind: "ok", text, undo: false };
        await refresh();
        return text;
      }
      case "HelpOverview":
        helpFor = "";
        return "Hilfe";
      case "HelpCommand":
        helpFor = out.data.name;
        return `Hilfe zu /${out.data.name}`;
    }
  }

  function footerExtra(done: number, f: string) {
    const parts = [];
    if (f) parts.push(`Filter ${f}`);
    if (done) parts.push(`${done} erledigt – /archive räumt auf`);
    return parts.join(" · ");
  }

  async function submit(text: string) {
    if (edit) {
      const e = edit;
      const r = await exec(e.line, { edit: text });
      if (r === "ok") {
        edit = null;
        cmd = "";
        await focusContent();
        selectNum(e.num);
      }
      return;
    }
    if (!text.trim()) return;
    bar?.remember(text);
    const r = await exec(text);
    if (r === "ok" && !edit) cmd = "";
  }

  function cancelEdit() {
    if (!edit) return;
    const num = edit.num;
    edit = null;
    cmd = "";
    status = { kind: "info", text: "Bearbeiten abgebrochen" };
    focusContent().then(() => selectNum(num));
  }

  // Vorschau beim Erfassen und Bearbeiten (SPEC 12.4, 12.6): zeigt, wie die Zeile
  // gespeichert würde. Beim Tippen nichts Rotes – Fehler erst bei Enter.
  let previewSeq = 0;
  $effect(() => {
    const e = edit;
    const text = cmd;
    const typingTask = !e && area === "cmd" && text.trim() !== "" && !text.trimStart().startsWith("/");
    if (!e && !typingTask) {
      linePreview = null;
      return;
    }
    const seq = ++previewSeq;
    (e ? api.preview(text) : api.previewAdd(text)).then((p) => {
      if (seq !== previewSeq) return; // ältere Antwort, inzwischen weitergetippt
      const t = p.task;
      const rel = relativeDue(text);
      const parts: { text: string; muted?: boolean }[] = [];
      parts.push({ text: e ? (t.done ? "wird als erledigt gespeichert" : "offen") : "neue Aufgabe" });
      if (t.priority) parts.push({ text: `Priorität ${t.priority}` });
      if (t.created) parts.push({ text: `erstellt ${t.created.slice(8, 10)}.${t.created.slice(5, 7)}.` });
      if (p.due_invalid) parts.push({ text: "fällig –", muted: true });
      else if (t.due) {
        const old = e?.old.match(/(?:^|\s)due:(\S+)/)?.[1];
        let d = `fällig ${label(t.due)}`;
        if (rel) d += ` (aus due:${rel})`;
        else if (old && old !== t.due) d += ` (vorher ${/^\d{4}/.test(old) ? label(old) : old})`;
        parts.push({ text: d });
      }
      const projects = t.projects.filter((x) => x !== p.project_added);
      if (projects.length) parts.push({ text: projects.join(" ") });
      if (p.project_added) parts.push({ text: `${p.project_added} (aktives Projekt)` });
      if (t.contexts.length) parts.push({ text: t.contexts.join(" ") });
      // Hinweis ohne Rot; als Fehler erscheint er erst beim Speichern
      const note = p.error && !p.due_invalid ? p.error : null;
      linePreview = { mode: e ? "edit" : "add", parts, note };
    });
  });

  /** Relativer due:-Wert im getippten Text, z. B. „fr“ – für „aus due:fr“. */
  function relativeDue(text: string): string | null {
    const v = text.match(/(?:^|\s)due:(\S+)/)?.[1];
    return v && !/^\d{4}-\d{2}-\d{2}$/.test(v) ? v : null;
  }

  $effect(() => {
    const w = dueWord;
    if (w === null || w === "") {
      dueDate = null;
      return;
    }
    api.resolveDue(w).then((d) => {
      if (dueWord === w) dueDate = d;
    }).catch(() => (dueDate = null));
  });
  const passivePicker = $derived(area === "cmd" && dueWord !== null && dueDismissed !== dueWord && !picker && !confirm && helpFor === null && !historyOpen);

  // ---------- Auswahl ----------

  const rows = $derived.by((): Entry[] => {
    if (view === "agenda" && agenda) return [...agenda.overdue, ...agenda.days.flatMap(([, e]) => e)];
    if (view === "list" && listing) return listing.entries;
    if (view === "calendar") return dayTasks;
    return [];
  });
  const current = $derived(rows[Math.min(sel, rows.length - 1)]);

  function selectNum(n: number | null) {
    if (n === null) return;
    const i = rows.findIndex((e) => e.num === n);
    if (i >= 0) sel = i;
  }

  function agendaCount(a: Agenda) {
    return a.overdue.length + a.days.reduce((s, [, e]) => s + e.length, 0);
  }

  // Projektkarten aus allen Aufgaben (inkl. done.txt)
  const cards = $derived.by(() => {
    const map = new Map<string, { name: string; open: Entry[]; done: number }>();
    for (const e of all) {
      for (const p of e.task.projects) {
        const k = p.toLowerCase();
        if (!map.has(k)) map.set(k, { name: p, open: [], done: 0 });
        const c = map.get(k)!;
        if (e.task.done) c.done++;
        else c.open.push(e);
      }
    }
    return [...map.values()]
      .filter((c) => c.open.length)
      .sort((a, b) => b.open.length - a.open.length || a.name.localeCompare(b.name))
      .map((c) => {
        const soon = c.open.filter((e) => e.task.due && e.task.due >= today && diffDays(e.task.due, today) < 7).length;
        const overdue = c.open.filter((e) => e.task.due && e.task.due < today).length;
        const next = c.open[0];
        return { ...c, soon, overdue, next };
      });
  });

  // ---------- Fälligkeit setzen (t, m, Datumswähler) ----------

  async function setDue(num: number, date: ISODate) {
    const raw = await api.line(num);
    const next = /(^|\s)due:\S+/.test(raw) ? raw.replace(/(^|\s)due:\S+/, `$1due:${date}`) : `${raw} due:${date}`;
    if (next === raw) {
      status = { kind: "info", text: "Keine Änderung" };
      return;
    }
    await exec(`/edit ${num}`, { edit: next });
  }

  function pick(date: ISODate) {
    const p = picker!;
    picker = null;
    if (p.target === "cmd") {
      tick().then(() => bar?.insertDue(date));
    } else {
      setDue(p.target, date).then(() => focusContent());
    }
  }

  // ---------- Tastatur (SPEC 12.2) ----------

  function inText(t: EventTarget | null) {
    return t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement;
  }

  async function onKey(e: KeyboardEvent) {
    if (info?.needs_setup) return;
    const mod = e.ctrlKey || e.metaKey;
    if (modal) return; // Dialoge behandeln ihre Tasten selbst
    const k = e.key;
    if (mod && /^[1-4]$/.test(k)) {
      e.preventDefault();
      await showView((["agenda", "list", "projects", "calendar"] as View[])[Number(k) - 1]);
      return;
    }
    if (mod && k === ",") {
      e.preventDefault();
      await openSettings();
      return;
    }
    if (mod && k.toLowerCase() === "l") {
      e.preventDefault();
      historyOpen = true;
      return;
    }
    if (mod && k.toLowerCase() === "k") {
      e.preventDefault();
      helpFor = "";
      return;
    }
    if (mod && k.toLowerCase() === "z") {
      if (inText(e.target) && (e.target as HTMLInputElement).value) return; // Undo im Textfeld
      e.preventDefault();
      await exec("/undo");
      return;
    }
    if (inText(e.target) || view === "settings") return;

    if (pendingPri !== null) {
      e.preventDefault();
      const n = pendingPri;
      pendingPri = null;
      if (/^[a-zA-Z-]$/.test(k)) await exec(`/pri ${n} ${k.toUpperCase()}`);
      else status = { kind: "info", text: "Priorität nicht geändert" };
      return;
    }

    if (k === "?") return void (e.preventDefault(), (helpFor = ""));
    if (k === "/" || k === ":") {
      // "/" springt in die Befehlszeile und beginnt gleich den Befehl – kein zweites "/" nötig.
      // Steht dort schon ein Entwurf, bleibt er unverändert.
      e.preventDefault();
      if (k === "/" && !cmd.trim()) cmd = "/";
      return focusCmd();
    }
    if (k === "Escape") {
      e.preventDefault();
      if (view === "list" && filter) {
        filter = "";
        await refresh();
      }
      return;
    }
    if (k === "u") return void (e.preventDefault(), exec("/undo"));

    if (view === "projects") return projectKeys(e);
    if (view === "calendar" && calendarKeys(e)) return;

    // Tasten, die den Fokus in ein Textfeld setzen, dürfen dort nicht als Zeichen ankommen
    if (["f", "n", "Tab"].includes(k)) e.preventDefault();
    const n = current?.num;
    const move = (d: number) => {
      sel = Math.max(0, Math.min(rows.length - 1, sel + d));
      marked = rows[sel]?.num ?? marked;
    };
    switch (k) {
      case "j":
      case "ArrowDown":
        move(1);
        break;
      case "k":
      case "ArrowUp":
        move(-1);
        break;
      case "f":
        await focusFilter();
        break;
      case "Tab": {
        if (view !== "list") return;
        const tabs = ["open", "soon", "done"] as const;
        await openTab(tabs[(tabs.indexOf(tab) + (e.shiftKey ? 2 : 1)) % 3]);
        break;
      }
      case "n":
        // Neue Aufgabe: leere Zeile. Ein angefangener Befehl („/…“) wird verworfen,
        // ein angefangener Aufgabentext bleibt stehen.
        if (cmd.trimStart().startsWith("/")) cmd = "";
        await focusCmd();
        break;
      default:
        if (!n || current.task.done) {
          if (["x", "e", "p", "t", "d"].includes(k) && current?.task.done && k !== "e") status = { kind: "info", text: `${n ?? ""} ist erledigt – nur e (bearbeiten) möglich` };
          if (!(k === "e" && n)) return;
        }
        if (k === "x") await exec(`/done ${n}`);
        else if (k === "e") await exec(`/edit ${n}`);
        else if (k === "d") await exec(`/del ${n}`);
        else if (k === "p") {
          pendingPri = n!;
          status = { kind: "info", text: `Priorität für ${n}: Buchstabe A–Z, - entfernt, andere Taste bricht ab` };
        } else if (k === "t") picker = { start: current.task.due ?? today, target: n! };
        else return;
    }
    e.preventDefault();
  }

  async function projectKeys(e: KeyboardEvent) {
    const c = cards[projSel];
    const cols = 3;
    const k = e.key;
    if (k === "ArrowRight" || k === "l") projSel = Math.min(cards.length - 1, projSel + 1);
    else if (k === "ArrowLeft" || k === "h") projSel = Math.max(0, projSel - 1);
    else if (k === "ArrowDown" || k === "j") projSel = Math.min(cards.length - 1, projSel + cols);
    else if (k === "ArrowUp" || k === "k") projSel = Math.max(0, projSel - cols);
    else if (k === "Enter" && c) await openInList(c.name);
    else if (k === "a" && c) await exec(`/use ${c.name}`);
    else if (k === "n" && c) {
      e.preventDefault();
      cmd = ` ${c.name}`;
      await focusCmd();
    } else return;
    e.preventDefault();
  }

  function calendarKeys(e: KeyboardEvent): boolean {
    const moves: Record<string, () => ISODate> = {
      ArrowLeft: () => addDays(calSel, -1),
      ArrowRight: () => addDays(calSel, 1),
      ArrowUp: () => addDays(calSel, -7),
      ArrowDown: () => addDays(calSel, 7),
      PageUp: () => addMonths(calSel, -1),
      PageDown: () => addMonths(calSel, 1),
      h: () => today,
    };
    if (moves[e.key]) {
      e.preventDefault();
      selectDay(moves[e.key]());
      return true;
    }
    if (e.key === "n") {
      e.preventDefault();
      cmd = ` due:${calSel}`;
      focusCmd();
      return true;
    }
    if (e.key === "m") {
      e.preventDefault();
      if (marked) setDue(marked, calSel);
      else status = { kind: "info", text: "Erst in Liste oder Agenda eine Aufgabe markieren (j/k), dann m" };
      return true;
    }
    if (e.key === "Enter") {
      e.preventDefault();
      openInList(`due=${calSel}`);
      return true;
    }
    return false; // j/k/x/e/… wirken auf die Aufgaben des Tages
  }

  // ---------- Tastenleiste ----------

  const keys = $derived.by((): [string, string, [string, string][]] => {
    if (edit) return ["Bearbeiten", "yellow", [["Enter", "speichern"], ["Esc", "abbrechen"], ["Tab", "vervollständigen · nach due: Kalender"], ["Strg ← →", "Wort springen"]]];
    if (area === "cmd")
      return ["Befehlszeile", "", [["Enter", "ausführen"], ["Tab", "vervollständigen · nach due: Kalender"], ["↑", "letzte Eingabe"], ["Esc", "zur Ansicht"], ["Strg K", "Hilfe"], ["Strg Z", "Undo"]]];
    if (area === "filter") return ["Filter", "", [["Enter", "übernehmen"], ["Esc", "zurück"]]];
    if (view === "settings") return ["Einstellungen", "", [["j k", "wählen"], ["← →", "Wert wechseln"], ["Enter", "Text ändern"], ["Entf", "auf Standard"], ["o", "config.toml im Editor"], ["Esc", "zurück"]]];
    if (view === "projects") return ["Projekte", "", [["← → ↑ ↓", "wählen"], ["Enter", "Aufgaben des Projekts"], ["a", "aktiv setzen (/use)"], ["n", "neue Aufgabe im Projekt"], ["/", "Befehlszeile"]]];
    if (view === "calendar")
      return ["Kalender", "", [["← →", "Tag"], ["↑ ↓", "Woche"], ["Bild ↑ ↓", "Monat"], ["h", "heute"], ["n", "neu an diesem Tag"], ["m", "markierte Aufgabe hierher"], ["Enter", "als Liste"], ["/", "Befehlszeile"]]];
    const k: [string, string][] = [["n", "neue Aufgabe"], ["j k", "bewegen"], ["x", "erledigt"], ["e", "bearbeiten"], ["p", "Priorität"], ["t", "Fälligkeit"], ["d", "löschen"]];
    if (view === "list") k.push(["f", "Filter"], ["Tab", "Reiter"]);
    k.push(["/", "Befehl"], ["u", "Undo"], ["?", "Hilfe"]);
    return [view === "list" ? "Liste" : "Agenda", "", k];
  });

  const candidates = $derived([
    "/add", "/ls", "/done", "/edit", "/del", "/pri", "/undo", "/archive", "/use", "/projects", "/contexts", "/agenda", "/help", "/quit",
    ...projects.map(([p]) => p),
    ...contexts.map(([c]) => c),
  ]);

  const views: [View, string, string][] = [
    ["agenda", "Agenda", "1"],
    ["list", "Liste", "2"],
    ["projects", "Projekte", "3"],
    ["calendar", "Kalender", "4"],
  ];

  // ---------- Aktionen für Maus und Tasten (SPEC 12.2) ----------
  // Klick und Taste rufen dieselbe Funktion auf, damit sie sich nicht auseinanderentwickeln.

  async function showView(v: View) {
    view = v;
    sel = 0;
    status = null;
    pendingPri = null;
    await refresh();
    if (area !== "cmd") await focusContent();
  }

  async function openSettings() {
    view = "settings";
    area = "content";
    pendingPri = null;
    await tick();
    settingsView?.focus();
  }

  /** Liste mit offenen Aufgaben zu einem Projekt, Kontext oder Tag. */
  async function openInList(f: string) {
    view = "list";
    tab = "open";
    filter = f;
    sel = 0;
    status = null;
    pendingPri = null;
    await refresh();
    await focusContent();
  }

  async function openTab(t: typeof tab) {
    tab = t;
    sel = 0;
    await refresh();
    await focusContent();
  }

  function selectDay(d: ISODate) {
    calSel = d;
    sel = 0;
    loadCalendar();
    focusContent();
  }

  function selectRow(i: number) {
    if (pendingPri !== null) {
      // „p“ galt der vorher markierten Aufgabe
      pendingPri = null;
      status = null;
    }
    sel = i;
    marked = rows[i]?.num ?? marked;
    focusContent();
  }

  async function editRow(num: number | null) {
    if (num === null) status = { kind: "info", text: "Aufgaben aus done.txt lassen sich nicht bearbeiten" };
    else if (edit?.num === num) await focusCmd(); // läuft schon: Entwurf behalten
    else await exec(`/edit ${num}`);
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="app">
  <div class="main">
    <!-- Klick wirkt wie die Taste daneben: Er nimmt der Befehlszeile den Fokus nicht -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <nav aria-label="Ansichten" onmousedown={(e) => e.preventDefault()}>
      <div class="brand">todo</div>
      {#each views as [v, name, n] (v)}
        <button class="nav" class:on={view === v} tabindex="-1" onclick={() => showView(v)}><span>{name}</span><span class="kbd">Strg {n}</span></button>
      {/each}
      <div class="sec navsec">Projekte</div>
      {#each projects.slice(0, 8) as [p, c] (p)}
        <button class="nav" class:hl={filter.toLowerCase().split(/\s+/).includes(p.toLowerCase()) || activeProject?.toLowerCase() === p.toLowerCase()} tabindex="-1"
          onclick={() => openInList(p)}><span class="pj">{p}</span><span class="muted">{c}</span></button>
      {/each}
      <div class="sec navsec">Kontexte</div>
      {#each contexts.slice(0, 6) as [p, c] (p)}
        <button class="nav" tabindex="-1" onclick={() => openInList(p)}><span class="cx">{p}</span><span class="muted">{c}</span></button>
      {/each}
      <div class="grow"></div>
      <button class="nav" class:on={view === "settings"} tabindex="-1" onclick={openSettings}><span>Einstellungen</span><span class="kbd">Strg ,</span></button>
    </nav>

    {#if view === "settings" && info}
      <Settings
        bind:this={settingsView}
        {info}
        onfocus={() => (area = "content")}
        onchanged={(i) => { applyInfo(i); refresh(); }}
        onclose={() => { view = "agenda"; focusContent(); }}
        onstatus={(kind, text, extra) => (status = { kind, text, extra })}
      />
    {:else}
      <div class="content" tabindex="-1" bind:this={content} role="listbox" aria-label="Aufgaben" onfocus={() => (area = "content")}>
        {#if view === "agenda" && agenda}
          <div class="agenda">
            <div class="col">
              <div class="head">
                <div><h1>Agenda</h1><span class="muted">{longLabel(today, true)}</span></div>
                <span class="muted">{agendaCount(agenda)} fällig bis {label(agenda.days[agenda.days.length - 1][0])} · {agenda.open_total} offen{agendaFilter ? ` · Filter ${agendaFilter}` : ""}</span>
              </div>
              {#if agenda.overdue.length}
                <section>
                  <h2 class="sec red">Überfällig</h2>
                  {#each agenda.overdue as e, i (e.num)}
                    <TaskRow entry={e} {today} onselect={() => selectRow(i)} onedit={() => editRow(e.num)} selected={sel === i} focused={sel === i && area === "content"} flash={flash === e.num} marked={edit?.num === e.num ? "edit" : ""} />
                  {/each}
                </section>
              {/if}
              {#each agenda.days as [day, entries], di (day)}
                {@const offset = agenda.overdue.length + agenda.days.slice(0, di).reduce((s, [, x]) => s + x.length, 0)}
                <section>
                  <h2 class="sec">{di === 0 ? "Heute · " : di === 1 ? "Morgen · " : di === 2 ? "Übermorgen · " : ""}{label(day)}</h2>
                  {#each entries as e, i (e.num)}
                    <TaskRow entry={e} {today} onselect={() => selectRow(offset + i)} onedit={() => editRow(e.num)} selected={sel === offset + i} focused={sel === offset + i && area === "content"} flash={flash === e.num} marked={edit?.num === e.num ? "edit" : ""} />
                  {:else}
                    <div class="muted none">Nichts fällig</div>
                  {/each}
                </section>
              {/each}
            </div>
            <aside class="panel">
              <h2 class="sec">Nächste 7 Tage</h2>
              {#each Array.from({ length: 7 }, (_, i) => addDays(today, i)) as d, i (d)}
                {@const c = all.filter((e) => !e.task.done && e.task.due === d).length}
                <div class="dayrow" class:muted={!c}><span class:strong={i === 0}>{label(d)}{i === 0 ? " · heute" : ""}</span><span>{c || "–"}</span></div>
              {/each}
              <div class="sep"></div>
              <div class="muted small">{all.filter((e) => !e.task.done && !e.task.due && e.num).length} Aufgaben ohne Fälligkeit · <span class="kbd">Strg 2</span></div>
            </aside>
          </div>
        {:else if view === "list"}
          <div class="list">
            <div class="head">
              <h1>Liste</h1>
              <div role="tablist" aria-label="Status" class="tabs">
                {#each [["open", "Offen"], ["soon", "Bald fällig"], ["done", "Erledigt"]] as [t, name] (t)}
                  <button role="tab" aria-selected={tab === t} class:on={tab === t} tabindex="-1" onclick={() => openTab(t as typeof tab)}>{name}</button>
                {/each}
              </div>
              <span class="grow"></span>
              <label for="flt" class="muted small">Filter <span class="kbd">f</span></label>
              <input
                id="flt"
                class="mono"
                bind:this={filterInput}
                bind:value={filter}
                placeholder="+projekt @kontext pri:A due<7d"
                onfocus={() => (area = "filter")}
                oninput={() => refresh()}
                onkeydown={async (e) => {
                  if (e.key === "Enter" || e.key === "Escape") {
                    e.preventDefault();
                    if (status?.kind === "err") status = null;
                    try {
                      listing = await api.list(listFilter());
                    } catch (err) {
                      status = { kind: "err", text: `Fehler: ${err}`, extra: "Filter bleibt stehen – korrigieren mit f" };
                    }
                    focusContent();
                  }
                }}
              />
            </div>
            <div class="rows">
              <div class="colhead muted"><span>NR</span><span>PRI</span><span>AUFGABE</span><span>ERSTELLT</span><span>FÄLLIG</span></div>
              {#each listing?.entries ?? [] as e, i (e.num ?? `d${i}`)}
                <TaskRow entry={e} {today} onselect={() => selectRow(i)} onedit={() => editRow(e.num)} selected={sel === i} focused={sel === i && area === "content"} flash={flash === e.num} marked={edit?.num === e.num ? "edit" : confirm?.preview.some(([n]) => n === e.num) ? "del" : ""} created />
              {:else}
                <div class="muted none">Keine Aufgaben für diesen Filter · <span class="kbd">Esc</span> Filter leeren</div>
              {/each}
            </div>
            {#if listing}<div class="muted small foot">{listing.entries.length} von {listing.total} Aufgaben{listing.done_in_todo ? ` · ${listing.done_in_todo} erledigt – /archive räumt auf` : ""}</div>{/if}
          </div>
        {:else if view === "projects"}
          <div class="projects">
            <div class="head"><h1>Projekte</h1><span class="muted">{cards.length} Projekte · {all.filter((e) => !e.task.done && e.num).length} offene Aufgaben</span></div>
            <div class="cards">
              {#each cards as c, i (c.name)}
                <button class="card" class:focused={projSel === i && area === "content"} class:active={activeProject?.toLowerCase() === c.name.toLowerCase()} tabindex="-1"
                  onclick={() => { projSel = i; openInList(c.name); }}>
                  <div class="crow"><span class="pj big">{c.name}</span><span class="muted small">{c.done} von {c.done + c.open.length} erledigt</span></div>
                  <div class="bar"><div style="width: {Math.round((100 * c.done) / (c.done + c.open.length))}%"></div></div>
                  <div class="crow small"><span>{c.open.length} offen</span>
                    {#if c.overdue}<span class="red">{c.overdue} überfällig</span>{:else if c.soon}<span class="yellow">{c.soon} fällig ≤ 7 Tage</span>{:else}<span class="muted">nichts fällig</span>{/if}</div>
                  <div class="muted small full">Nächste: <span class="text">{c.next.task.body.split(/\s+/).filter((w) => !/^[+@]\S/.test(w) && !w.startsWith("due:")).join(" ")}</span>{c.next.task.due ? ` · ${label(c.next.task.due)}` : c.next.task.priority ? ` · (${c.next.task.priority})` : ""}</div>
                </button>
              {/each}
            </div>
            <h2 class="sec">Kontexte</h2>
            <div class="chips">{#each contexts as [c, n] (c)}<button class="cx chip" tabindex="-1" onclick={() => openInList(c)}>{c} · {n}</button>{/each}</div>
            <div class="muted small">„Erledigt“ zählt auch done.txt mit, nur lesend – wie <span class="mono">/ls status:all</span>.</div>
          </div>
        {:else if view === "calendar"}
          {@const y = Number(calSel.slice(0, 4))}
          {@const m = Number(calSel.slice(5, 7))}
          <div class="calendar">
            <div class="cal">
              <div class="head"><h1>{MONTHS[m - 1]} {y}</h1><span class="kbd">Bild ↑ ↓</span></div>
              <div class="grid">
                {#each ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] as wd (wd)}<div class="wd">{wd}</div>{/each}
                {#each monthGrid(y, m) as d (d)}
                  <button class="day" class:out={Number(d.slice(5, 7)) !== m} class:today={d === today} class:sel={d === calSel} class:focused={d === calSel && area === "content"} tabindex="-1"
                    onclick={(e) => (e.detail === 2 ? openInList(`due=${calSel}`) : selectDay(d))}>
                    <span>{Number(d.slice(8))}</span>
                    {#if monthCounts.get(d)}<span class="cnt" class:late={d < today}>{monthCounts.get(d)}</span>{/if}
                  </button>
                {/each}
              </div>
            </div>
            <aside class="panel">
              <div><h2 class="dtitle">{longLabel(calSel)}</h2><span class="muted small">{calSel === today ? "heute" : diffDays(calSel, today) > 0 ? `in ${diffDays(calSel, today)} Tagen` : `vor ${-diffDays(calSel, today)} Tagen`} · {dayTasks.length} Aufgaben fällig</span></div>
              {#each dayTasks as e, i (e.num)}
                <TaskRow entry={e} {today} onselect={() => selectRow(i)} onedit={() => editRow(e.num)} selected={sel === i} flash={flash === e.num} compact />
              {:else}
                <div class="muted none">Nichts fällig</div>
              {/each}
              <div class="sep"></div>
              <div class="small hints">
                <span><span class="kbd">n</span> neue Aufgabe mit <span class="mono">due:{calSel}</span></span>
                <span><span class="kbd">m</span> markierte Aufgabe{marked ? ` (${marked})` : ""} auf diesen Tag</span>
              </div>
            </aside>
          </div>
        {/if}
      </div>
    {/if}
  </div>

  {#if linePreview}
    <div class="statusline {linePreview.mode === 'edit' ? 'edit' : 'preview'}" aria-live="polite">
      <strong class={linePreview.mode === "edit" ? "yellowt" : "bluet"}>Vorschau</strong>
      <span>
        {#each linePreview.parts as part, i (i)}{i ? " · " : ""}<span class:muted={part.muted}>{part.text}</span>{/each}
      </span>
      {#if linePreview.note}<span class="muted small">· {linePreview.note}</span>{/if}
      <span class="grow"></span>
      <span class="muted small">{linePreview.mode === "edit" ? "Enter speichert die Zeile 1:1" : "Enter speichert"}</span>
    </div>
  {:else if status}
    <div class="statusline {status.kind}" role={status.kind === "err" ? "alert" : "status"}>
      <span class="mono-if">{status.text}</span>
      <span class="grow"></span>
      {#if status.extra}<span class="muted small">{status.extra}</span>{/if}
      {#if status.undo !== undefined}<span class="small muted">{#if status.undo}<span class="kbd">Strg Z</span> rückgängig · {/if}<span class="kbd">Strg L</span> Verlauf</span>{/if}
    </div>
  {/if}

  <CommandBar
    bind:this={bar}
    bind:value={cmd}
    prompt={edit ? `bearbeiten ${edit.num}>` : activeProject ? `todo ${activeProject}>` : "todo>"}
    mode={edit ? "edit" : "normal"}
    focused={area === "cmd"}
    error={cmdError}
    {candidates}
    onsubmit={submit}
    onescape={() => {
      // Erst den Kalender ausblenden, dann wie gewohnt
      if (passivePicker) return void (dueDismissed = dueWord);
      edit ? cancelEdit() : ((status = status?.kind === "err" ? null : status), focusContent());
    }}
    ondue={(v) => {
      if (v !== dueWord) dueDismissed = null;
      dueWord = v;
    }}
    onfocus={() => (area = "cmd")}
    onpicker={async (v) => {
      const d = v ? await api.resolveDue(v).catch(() => null) : null;
      picker = { start: d ?? today, target: "cmd" };
    }}
    onnotice={(t) => (status = { kind: "info", text: t })}
  />

  <div class="keys">
    <span class="title" class:yellowt={keys[1] === "yellow"}>{keys[0]}</span>
    {#each keys[2] as [k, what] (k + what)}<span><span class="kbd">{k}</span> {what}</span>{/each}
    {#if pendingPri}<span class="yellowt">Priorität für {pendingPri}: A–Z oder -</span>{/if}
  </div>

  {#if picker}
    <DatePicker start={picker.start} {today} onpick={pick} oncancel={() => { const t = picker?.target; picker = null; t === "cmd" ? focusCmd() : focusContent(); }} />
  {:else if passivePicker}
    <DatePicker passive start={dueDate ?? today} marked={!!dueDate} {today} onpick={(d) => bar?.insertDue(d)} oncancel={() => (dueDismissed = dueWord)} />
  {/if}
  {#if confirm}
    <Confirm
      title={confirm.danger ? (confirm.preview.length > 1 ? "Aufgaben löschen?" : "Aufgabe löschen?") : "Archivieren?"}
      preview={confirm.preview}
      question={confirm.danger ? "Die Zeile wird zur Leerzeile, damit alle anderen Nummern gleich bleiben. Endgültig entfernt wird sie erst mit /archive. Mit Strg Z rückgängig." : confirm.question}
      danger={confirm.danger}
      onanswer={async (yes) => {
        const c = confirm!;
        confirm = null;
        if (yes) await exec(c.line, { confirm: true });
        else status = { kind: "info", text: "Abgebrochen" };
        cmd = "";
        await focusContent();
      }}
    />
  {/if}
  {#if helpFor !== null}
    <Help
      initial={helpFor}
      keys={keys[2]}
      onclose={() => { helpFor = null; area === "cmd" ? focusCmd() : focusContent(); }}
      onexample={(line) => { helpFor = null; cmd = line; focusCmd(); }}
    />
  {/if}
  {#if historyOpen}
    <History items={log} onclose={() => { historyOpen = false; area === "cmd" ? focusCmd() : focusContent(); }} />
  {/if}
  {#if info?.needs_setup}
    <Setup ondone={async (i) => { applyInfo(i); await start(); }} />
  {/if}
</div>

<style>
  .app {
    position: relative;
    height: 100vh;
    display: flex;
    flex-direction: column;
  }
  .main {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  nav {
    width: 220px;
    flex-shrink: 0;
    padding: 16px 12px;
    background: var(--panel);
    border-right: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-y: auto;
  }
  .brand {
    font-weight: 700;
    font-size: 1.15em;
    padding: 0 12px 14px;
  }
  .nav {
    all: unset;
    box-sizing: border-box;
    display: flex;
    justify-content: space-between;
    align-items: center;
    height: 34px;
    padding: 0 12px;
    border-radius: 6px;
    cursor: pointer;
  }
  .nav.on {
    background: var(--sel);
  }
  .nav.hl {
    box-shadow: inset 0 0 0 1px var(--line2);
  }
  .navsec {
    margin: 18px 12px 6px;
  }
  .grow {
    flex: 1;
  }
  .content {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 22px 28px;
    outline: none;
  }
  h1 {
    margin: 0;
    font-size: 1.7em;
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
    padding: 0 12px;
  }
  .head > div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .agenda {
    display: flex;
    gap: 28px;
  }
  .col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  section .sec {
    padding: 0 12px;
  }
  .red {
    color: var(--red);
  }
  .yellow {
    color: var(--yellow);
  }
  .yellowt {
    color: var(--yellow);
    font-weight: 600;
  }
  .none {
    padding: 8px 12px 8px calc(5em + 28px);
  }
  .panel {
    width: 250px;
    flex-shrink: 0;
    align-self: flex-start;
    padding: 16px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .dayrow {
    display: flex;
    justify-content: space-between;
  }
  .strong {
    font-weight: 600;
  }
  .sep {
    height: 1px;
    background: var(--line);
  }
  .small {
    font-size: 0.88em;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .list .head {
    align-items: center;
    justify-content: flex-start;
  }
  .head > .tabs {
    display: flex;
    flex-direction: row;
    gap: 4px;
  }
  .tabs button {
    all: unset;
    height: 32px;
    padding: 0 12px;
    border-radius: 6px;
    cursor: pointer;
  }
  .tabs button.on {
    background: var(--sel);
  }
  #flt {
    width: 280px;
  }
  .rows {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .colhead {
    display: grid;
    grid-template-columns: 2.6em 2.4em minmax(0, 1fr) 6em 9.5em;
    gap: 8px;
    padding: 0 12px;
  }
  /* Schriftgröße an den Zellen, damit die Spaltenbreiten (em) denen der Zeilen entsprechen */
  .colhead > span {
    font-size: 0.86em;
    letter-spacing: 0.06em;
  }
  .foot {
    padding: 0 12px;
  }
  .projects {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
  }
  .card {
    all: unset;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    cursor: pointer;
    min-width: 0;
  }
  .card.focused {
    outline: 2px solid var(--blue);
    outline-offset: -1px;
    background: var(--sel);
  }
  .card.active {
    border-color: var(--blue);
  }
  .crow {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  .big {
    font-size: 1.05em;
  }
  .bar {
    height: 6px;
    background: var(--line);
    border-radius: 3px;
    overflow: hidden;
  }
  .bar div {
    height: 6px;
    background: var(--green);
  }
  .full {
    overflow-wrap: anywhere;
  }
  .text {
    color: var(--text);
  }
  .chips {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .chip {
    padding: 6px 10px;
    border: 0;
    font-family: inherit;
    cursor: pointer;
  }
  .calendar {
    display: flex;
    gap: 24px;
  }
  .cal {
    width: 640px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 6px;
  }
  .wd {
    text-align: center;
    font-size: 0.86em;
    color: var(--muted);
  }
  .day {
    all: unset;
    box-sizing: border-box;
    height: 74px;
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--panel);
    border: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    cursor: pointer;
  }
  .day.out {
    background: transparent;
    color: var(--faint);
  }
  .day.today {
    border-color: var(--green);
    color: var(--green);
    font-weight: 700;
  }
  .day.sel {
    background: var(--sel);
  }
  .day.focused {
    outline: 2px solid var(--blue);
    outline-offset: -1px;
  }
  .cnt {
    align-self: flex-start;
    font-size: 0.86em;
    font-weight: 600;
    border-radius: 10px;
    padding: 0 8px;
    line-height: 20px;
    background: color-mix(in srgb, var(--blue) 18%, transparent);
    color: var(--blue);
  }
  .cnt.late {
    background: var(--red-bg);
    color: var(--red);
  }
  .calendar .panel {
    flex: 1;
    width: auto;
    min-width: 0;
  }
  .dtitle {
    margin: 0;
    font-size: 1.25em;
  }
  .hints {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .statusline {
    min-height: 44px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 16px;
    border-top: 1px solid var(--line);
    font-size: 0.95em;
    overflow-wrap: anywhere;
  }
  .statusline > .small {
    flex-shrink: 0;
  }
  .statusline.ok {
    background: var(--green-bg);
    border-top-color: var(--green-line);
  }
  .statusline.ok .mono-if {
    font-family: "JetBrains Mono", ui-monospace, monospace;
  }
  .statusline.err {
    background: var(--red-bg);
    color: var(--red);
    border-top-color: var(--red-ring);
  }
  .statusline.filter {
    background: color-mix(in srgb, var(--blue) 10%, transparent);
    border-top-color: var(--blue-ring);
  }
  .statusline.preview {
    background: color-mix(in srgb, var(--blue) 7%, transparent);
    border-top-color: var(--blue-ring);
  }
  .bluet {
    color: var(--blue);
    font-weight: 600;
  }
  .statusline.edit {
    background: var(--yellow-bg);
    border-top-color: var(--yellow-line);
  }
  .keys {
    height: 32px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 0 16px;
    background: var(--panel);
    font-size: 0.86em;
    color: var(--muted);
    overflow: hidden;
    white-space: nowrap;
  }
  .keys .title {
    font-weight: 600;
  }
</style>
