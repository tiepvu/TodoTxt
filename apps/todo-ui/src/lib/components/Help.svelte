<script lang="ts">
  // Hilfe-Bereich (SPEC 12.5): links Befehle mit Suche, rechts Details und Beispiele.
  import { onMount } from "svelte";
  import { api, type HelpEntry } from "../api";

  let {
    initial = "",
    keys,
    onclose,
    onexample,
  }: { initial?: string; keys: [string, string][]; onclose: () => void; onexample: (line: string) => void } = $props();

  let entries = $state<HelpEntry[]>([]);
  let query = $state("");
  let sel = $state(0);
  let area = $state<"list" | "examples">("list");
  let exSel = $state(0);
  let search: HTMLInputElement;

  const groups: [string, string[]][] = [
    ["Kern", ["add", "ls", "done", "edit", "del", "undo", "archive", "help", "quit"]],
    ["Komfort", ["use", "pri", "projects", "contexts"]],
    ["Überblick", ["agenda"]],
  ];

  const shown = $derived(
    entries.filter((e) => {
      const q = query.trim().toLowerCase();
      return !q || e.name.includes(q) || e.aliases.some((a) => a.includes(q)) || e.summary.toLowerCase().includes(q);
    }),
  );
  const ordered = $derived(groups.flatMap(([, names]) => names.map((n) => shown.find((e) => e.name === n)).filter((e) => !!e)) as HelpEntry[]);
  const current = $derived(ordered[Math.min(sel, ordered.length - 1)]);

  onMount(async () => {
    entries = await api.help();
    const i = ordered.findIndex((e) => e.name === initial || e.aliases.includes(initial));
    if (i >= 0) sel = i;
    search.focus();
  });

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (area === "examples") area = "list";
      else if (query) query = "";
      else onclose();
    } else if (e.key === "Tab") {
      e.preventDefault();
      area = area === "list" && current?.examples.length ? "examples" : "list";
      exSel = 0;
    } else if (e.key === "ArrowDown" || (e.key === "j" && e.ctrlKey)) {
      e.preventDefault();
      if (area === "list") sel = Math.min(sel + 1, ordered.length - 1);
      else exSel = Math.min(exSel + 1, (current?.examples.length ?? 1) - 1);
    } else if (e.key === "ArrowUp" || (e.key === "k" && e.ctrlKey)) {
      e.preventDefault();
      if (area === "list") sel = Math.max(sel - 1, 0);
      else exSel = Math.max(exSel - 1, 0);
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (area === "list" && current?.examples.length) {
        area = "examples";
        exSel = 0;
      } else if (area === "examples" && current) {
        onexample(current.examples[exSel]);
      }
    }
  }
</script>

<div class="backdrop">
  <div role="dialog" tabindex="-1" aria-modal="true" aria-labelledby="help-title" class="help" onkeydown={key}>
    <div class="top">
      <h2 id="help-title">Hilfe</h2>
      <label for="hs" class="muted small">Suchen</label>
      <input id="hs" bind:this={search} bind:value={query} oninput={() => (sel = 0)} placeholder="Befehl oder Stichwort tippen" />
      <span class="grow"></span>
      <span class="muted small">öffnen mit <span class="kbd">?</span> oder <span class="mono">/help</span></span>
    </div>
    <div class="body">
      <div class="list" role="listbox" aria-label="Befehle">
        {#each groups as [title, names] (title)}
          {#if ordered.some((e) => names.includes(e.name))}
            <h3 class="sec">{title}</h3>
            {#each ordered.filter((e) => names.includes(e.name)) as e (e.name)}
              <button
                class="cmd"
                class:on={current?.name === e.name}
                class:focus={current?.name === e.name && area === "list"}
                tabindex="-1"
                onclick={() => { sel = ordered.indexOf(e); area = "list"; exSel = 0; }}
              >
                <span class="mono">/{e.name}</span><span class="mono muted">{e.aliases.map((a) => "/" + a).join(" ")}</span><span class="mono muted">{e.usage}</span><span class="muted ell">{e.summary}</span>
              </button>
            {/each}
          {/if}
        {/each}
        {#if !ordered.length}<p class="muted">Kein Befehl passt zu „{query}“</p>{/if}
      </div>
      {#if current}
        <div class="detail">
          <div class="title"><span class="mono big">/{current.name}</span><span class="mono muted small">{current.usage}{current.aliases.length ? ` · Kurz: ${current.aliases.map((a) => "/" + a).join(", ")}` : ""}</span></div>
          <p class="text">{current.text.split("\n").slice(1).join("\n").trim()}</p>
          {#if current.examples.length}
            <h3 class="sec">Beispiele</h3>
            {#each current.examples as ex, i (ex)}
              <button class="ex mono" class:focus={area === "examples" && exSel === i} tabindex="-1" onclick={() => onexample(ex)}>{ex}</button>
            {/each}
          {/if}
          <div class="sep"></div>
          <h3 class="sec">Tasten in der Ansicht</h3>
          <div class="keys">
            {#each keys as [k, what] (k)}<span><span class="kbd">{k}</span> {what}</span>{/each}
          </div>
        </div>
      {/if}
    </div>
    <div class="muted small">
      <span class="kbd">↑ ↓</span> wählen · Tippen sucht · <span class="kbd">Tab</span> zu den Beispielen · <span class="kbd">Enter</span> Beispiel in die Befehlszeile · <span class="kbd">Esc</span> schließen
    </div>
  </div>
</div>

<style>
  .help {
    width: 1000px;
    max-width: calc(100vw - 80px);
    max-height: calc(100vh - 140px);
    padding: 22px 24px;
    background: var(--panel2);
    border: 1px solid var(--line2);
    border-radius: 10px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  h2 {
    margin: 0;
    font-size: 1.3em;
  }
  input {
    width: 300px;
  }
  .grow {
    flex: 1;
  }
  .body {
    display: flex;
    gap: 24px;
    min-height: 0;
    overflow: hidden;
  }
  .list {
    width: 470px;
    flex-shrink: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .cmd {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 82px 60px 90px minmax(0, 1fr);
    gap: 8px;
    align-items: center;
    width: 100%;
    min-height: 28px;
    padding: 0 10px;
    border-radius: 5px;
    font-size: 0.93em;
    cursor: pointer;
  }
  .cmd.on {
    background: var(--sel);
  }
  .focus {
    outline: 2px solid var(--blue);
    outline-offset: -2px;
  }
  .ell {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .detail {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding-left: 24px;
    border-left: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .title {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  .big {
    font-size: 1.5em;
    font-weight: 700;
  }
  .text {
    margin: 0;
    white-space: pre-line;
    line-height: 1.5;
  }
  .ex {
    all: unset;
    box-sizing: border-box;
    padding: 6px 10px;
    border-radius: 5px;
    background: var(--input);
    border: 1px solid var(--line);
    cursor: pointer;
    font-size: 0.93em;
  }
  .sep {
    height: 1px;
    background: var(--line);
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    font-size: 0.9em;
  }
  .small {
    font-size: 0.86em;
  }
</style>
