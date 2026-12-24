<script lang="ts">
  // Einstellungen (Strg ,): config.toml, gilt für CLI und App (SPEC 12.8).
  import { onMount } from "svelte";
  import { openPath } from "@tauri-apps/plugin-opener";
  import { api, type Info, type SettingRow } from "../api";

  let { info, onchanged, onclose, onstatus, onfocus }: {
    info: Info;
    onchanged: (info: Info) => void;
    onclose: () => void;
    onstatus: (kind: "ok" | "err", text: string, extra?: string) => void;
    onfocus: () => void;
  } = $props();

  type Kind = { label: string; group: string; choices?: [unknown, string][]; text?: "path" | "int" | "sort"; note?: string };
  const meta: Record<string, Kind> = {
    file: { label: "todo.txt", group: "Datei", text: "path" },
    start_view: { label: "Startansicht", group: "Allgemein – CLI und App", choices: [["Agenda", "Agenda"], ["Ls", "Liste"], ["None", "Nichts (nur CLI)"]] },
    agenda_days: { label: "Tage in der Agenda", group: "Allgemein – CLI und App", text: "int", note: "1–14" },
    date_on_add: { label: "Erstellungsdatum bei neuen Aufgaben", group: "Allgemein – CLI und App", choices: [[true, "Ja"], [false, "Nein"]] },
    default_sort: { label: "Sortierung der Liste", group: "Allgemein – CLI und App", text: "sort", note: "z. B. priority due created" },
    color: { label: "Farben im Terminal", group: "Allgemein – CLI und App", choices: [[true, "Ja"], [false, "Nein"]] },
    "app.theme": { label: "Design", group: "App", choices: [["System", "System"], ["Hell", "Hell"], ["Dunkel", "Dunkel"]] },
    "app.font_size": { label: "Schriftgröße", group: "App", text: "int", note: "11–22" },
    // Kein Eintrag in config.toml, sondern eine Verknüpfung (nur macOS)
    cli: { label: "Befehl todo im Terminal", group: "App", choices: [[true, "Ja"], [false, "Nein"]] },
  };
  // Werte in der Datei sind klein geschrieben, die Anzeige nutzt die Rust-Namen
  const toFile: Record<string, Record<string, string>> = {
    start_view: { Agenda: "agenda", Ls: "ls", None: "none" },
    "app.theme": { System: "system", Hell: "hell", Dunkel: "dunkel" },
  };
  const sortNames: Record<string, string> = { priority: "Priorität", due: "Fälligkeit", created: "Erstellt" };

  let rows = $state<SettingRow[]>([]);
  let sel = $state(0);
  let editing = $state<string | null>(null);
  let draft = $state("");
  let box: HTMLDivElement;
  let input = $state<HTMLInputElement>();

  async function load() {
    rows = await api.settings();
  }
  export function focus() {
    box.focus();
  }
  onMount(focus);
  // Auch nach Änderungen im Editor: `info` wird bei jeder neuen Konfiguration ersetzt
  $effect(() => {
    void info;
    load();
  });

  function show(r: SettingRow): string {
    const m = meta[r.key];
    if (m?.choices) return m.choices.find(([v]) => v === r.value)?.[1] ?? String(r.value);
    if (r.key === "default_sort") return (r.value as string[]).map((k) => sortNames[k] ?? k).join(" › ");
    return String(r.value ?? "");
  }

  async function save(key: string, value: unknown | null, shown: string) {
    if (key === "cli") return setCli(value === true);
    try {
      const v = value !== null && toFile[key] ? toFile[key][value as string] : value;
      const next = await api.setSetting(key, v);
      onchanged(next);
      onstatus("ok", value === null ? `Zurückgesetzt: ${key} gilt wieder mit Standardwert` : `Gespeichert: ${key} = ${JSON.stringify(v)} in config.toml · ${shown}`,
        key === "start_view" ? value === "None" ? "gilt ab dem nächsten Start der CLI · die App zeigt die Agenda" : "gilt ab dem nächsten Start von CLI und App" : key === "file" ? "neue Datei geladen · Undo und /use zurückgesetzt" : "");
    } catch (e) {
      onstatus("err", `Fehler: ${e}`);
    }
  }

  let linking = false;
  async function setCli(on: boolean) {
    if (linking) return; // der Kennwort-Dialog von macOS ist noch offen
    linking = true;
    try {
      const other = await api.setCli(on);
      onstatus("ok", on ? "Eingerichtet: todo startet jetzt im Terminal" : "Entfernt: Befehl todo im Terminal",
        other ? `auch installiert: ${other} – im Terminal kann diese Version Vorrang haben` : "");
    } catch (e) {
      onstatus("err", `Fehler: ${e}`);
    }
    linking = false;
    await load();
  }

  function cycle(dir: number) {
    const r = rows[sel];
    const m = meta[r.key];
    if (!m?.choices) return;
    const i = m.choices.findIndex(([v]) => v === r.value);
    const [v, name] = m.choices[(i + dir + m.choices.length) % m.choices.length];
    save(r.key, v, name);
  }

  function startEdit() {
    const r = rows[sel];
    const m = meta[r.key];
    if (r.source === "aus TODO_FILE") {
      onstatus("err", "Die Datei kommt aus TODO_FILE und lässt sich hier nicht ändern");
      return;
    }
    if (m?.choices) return cycle(1);
    editing = r.key;
    draft = r.key === "default_sort" ? (r.value as string[]).join(" ") : String(r.value ?? "");
    queueMicrotask(() => input?.focus());
  }

  /** Klick auf eine Zeile wählt sie aus wie j/k; ein anderes offenes Feld wird wie mit Esc verworfen. */
  function selectRow(i: number) {
    if (editing === rows[i].key) return;
    sel = i;
    editing = null;
    box.focus();
  }

  async function commit() {
    const key = editing!;
    const m = meta[key];
    let value: unknown = draft.trim();
    if (m.text === "int") value = Number(draft);
    if (m.text === "sort") value = draft.trim().split(/[\s,›>]+/).filter(Boolean);
    editing = null;
    await save(key, value, draft.trim());
    box.focus();
  }

  async function key(e: KeyboardEvent) {
    if (editing) {
      if (e.key === "Enter") {
        e.preventDefault();
        await commit();
      } else if (e.key === "Escape") {
        e.preventDefault();
        editing = null;
        box.focus();
      }
      return;
    }
    const k = e.key;
    if (k === "j" || k === "ArrowDown") sel = Math.min(sel + 1, rows.length - 1);
    else if (k === "k" || k === "ArrowUp") sel = Math.max(sel - 1, 0);
    else if (k === "ArrowRight") cycle(1);
    else if (k === "ArrowLeft") cycle(-1);
    else if (k === "Enter") startEdit();
    else if (k === "Delete" || k === "Backspace") {
      const r = rows[sel];
      if (r.source === "aus config.toml") save(r.key, null, "");
    } else if (k === "o") {
      try {
        await openPath(await api.configFile());
      } catch (err) {
        onstatus("err", `Fehler: ${err}`);
      }
    } else if (k === "Escape") onclose();
    else return;
    e.preventDefault();
  }

  const grouped = $derived(
    ["Datei", "Allgemein – CLI und App", "App"].map((g) => [g, rows.map((r, i) => [r, i] as const).filter(([r]) => meta[r.key]?.group === g)] as const),
  );
</script>

<div class="settings" tabindex="-1" bind:this={box} onkeydown={key} onfocusin={onfocus} role="listbox" aria-label="Einstellungen">
  <div class="head">
    <div>
      <h1>Einstellungen</h1>
      <span class="muted small"><span class="mono">{info.config_path ?? "config.toml"}</span> · gilt für CLI und App · Änderungen werden sofort gespeichert</span>
    </div>
    <span class="muted small"><span class="kbd">o</span> im Editor öffnen</span>
  </div>
  {#each grouped as [g, items] (g)}
    <section>
      <h2 class="sec">{g}</h2>
      {#each items as [r, i] (r.key)}
        <!-- Tasten behandelt der Container -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="row" class:focused={i === sel} role="option" tabindex="-1" aria-selected={i === sel} onclick={() => selectRow(i)}>
          <div class="lab"><span class:strong={i === sel}>{meta[r.key]?.label ?? r.key}</span><span class="mono key">{r.key === "cli" ? "/usr/local/bin/todo" : r.key.replace("app.", "[app] ")}</span></div>
          <div>
            {#if editing === r.key}
              <input class="mono" bind:this={input} bind:value={draft} aria-label={meta[r.key]?.label} />
              {#if meta[r.key]?.note}<span class="muted small"> {meta[r.key].note}</span>{/if}
            {:else if meta[r.key]?.choices}
              <div class="seg" role="radiogroup" aria-label={meta[r.key].label}>
                {#each meta[r.key].choices! as [v, name] (name)}
                  <button role="radio" aria-checked={v === r.value} class:on={v === r.value} tabindex="-1" onclick={() => save(r.key, v, name)}>{name}</button>
                {/each}
              </div>
            {:else}
              <button class="val" class:mono={r.key === "file" || meta[r.key]?.text === "int"} tabindex="-1" onclick={(e) => { e.stopPropagation(); sel = i; startEdit(); }}>{show(r)}</button>
            {/if}
          </div>
          <span class="src">{r.key === "color" ? "nur CLI" : r.source}</span>
        </div>
      {/each}
    </section>
  {/each}
  {#if info.warnings.length}
    <div class="warn">{#each info.warnings as w (w)}<div>{w}</div>{/each}</div>
  {/if}
</div>

<style>
  .row {
    cursor: default;
  }
  .val {
    all: unset;
    cursor: text;
    overflow-wrap: anywhere;
  }
  .val.mono {
    font-family: "JetBrains Mono", ui-monospace, monospace;
  }
  .settings {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 22px 28px;
    outline: none;
    overflow-y: auto;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    padding: 0 14px;
  }
  h1 {
    margin: 0 0 4px;
    font-size: 1.7em;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .sec {
    padding: 0 14px;
  }
  .row {
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr) 190px;
    gap: 16px;
    align-items: center;
    min-height: 46px;
    padding: 4px 14px;
    border-radius: 6px;
  }
  .row.focused {
    background: var(--sel);
    outline: 2px solid var(--blue);
    outline-offset: -2px;
  }
  .lab {
    display: flex;
    flex-direction: column;
  }
  .strong {
    font-weight: 600;
  }
  .key {
    font-size: 0.8em;
    color: var(--muted);
  }
  .src {
    font-size: 0.86em;
    color: var(--muted);
    text-align: right;
  }
  .seg {
    display: flex;
  }
  .seg button {
    all: unset;
    height: 30px;
    padding: 0 12px;
    border: 1px solid var(--line2);
    margin-left: -1px;
    cursor: pointer;
    font-size: 0.93em;
  }
  .seg button:first-child {
    border-radius: 6px 0 0 6px;
  }
  .seg button:last-child {
    border-radius: 0 6px 6px 0;
  }
  .seg button.on {
    background: var(--blue);
    color: var(--on-blue);
    border-color: var(--blue);
    font-weight: 600;
  }
  .small {
    font-size: 0.86em;
  }
  .warn {
    color: var(--yellow);
    font-size: 0.9em;
    padding: 0 14px;
  }
</style>
