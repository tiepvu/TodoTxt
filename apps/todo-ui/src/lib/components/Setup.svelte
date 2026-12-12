<script lang="ts">
  // Erster Start (SPEC 12.8): Pfad zur todo.txt wählen, per Tastatur.
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, type Info } from "../api";

  let { ondone }: { ondone: (info: Info) => void } = $props();
  let path = $state("~/todo.txt");
  let error = $state("");
  let options = $state<string[]>([]);
  let input: HTMLInputElement;

  onMount(() => input.focus());

  async function key(e: KeyboardEvent) {
    if (e.key === "Tab") {
      e.preventDefault();
      options = await api.completePath(path);
      if (options.length === 1) path = options[0];
      else if (options.length > 1) {
        let common = options[0];
        for (const o of options) while (!o.startsWith(common)) common = common.slice(0, -1);
        if (common.length > path.length) path = common;
      }
    } else if (e.key === "Enter") {
      e.preventDefault();
      try {
        ondone(await api.setupFile(path));
      } catch (err) {
        error = String(err);
      }
    } else if (e.key === "Escape") {
      e.preventDefault();
      getCurrentWindow().close();
    } else if (e.key.toLowerCase() === "o" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      const picked = await open({ multiple: false, directory: false });
      if (typeof picked === "string") path = picked;
    }
  }
</script>

<div class="backdrop">
  <div class="setup" role="dialog" aria-modal="true" aria-labelledby="setup-title">
    <h2 id="setup-title">Willkommen bei todo</h2>
    <p class="muted">Keine todo.txt gefunden. Wo sollen deine Aufgaben liegen? Der Pfad wird als <span class="mono">file</span> in config.toml gespeichert und gilt auch für die CLI.</p>
    <label for="setup-path" class="sec">Pfad zur todo.txt</label>
    <input id="setup-path" class="mono" bind:this={input} bind:value={path} onkeydown={key} oninput={() => (error = "")} aria-invalid={!!error} />
    {#if options.length > 1}
      <div class="mono opts">{#each options as o (o)}<span>{o}</span>{/each}</div>
    {/if}
    {#if error}<p class="err">{error}</p>{:else}<p class="muted small">Existiert die Datei noch nicht, wird sie beim ersten Speichern angelegt.</p>{/if}
    <div class="keys muted small">
      <span><span class="kbd">Tab</span> vervollständigen</span>
      <span><span class="kbd">Strg O</span> Datei auswählen</span>
      <span><span class="kbd">Enter</span> übernehmen</span>
      <span><span class="kbd">Esc</span> beenden</span>
    </div>
  </div>
</div>

<style>
  .setup {
    width: 600px;
    padding: 28px;
    background: var(--panel2);
    border: 1px solid var(--line2);
    border-radius: 10px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2 {
    margin: 0;
    font-size: 1.4em;
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  input {
    width: 100%;
    height: 38px;
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    font-size: 0.86em;
    color: var(--muted);
  }
  .err {
    color: var(--red);
  }
  .keys {
    display: flex;
    gap: 16px;
    flex-wrap: wrap;
  }
  .small {
    font-size: 0.86em;
  }
</style>
