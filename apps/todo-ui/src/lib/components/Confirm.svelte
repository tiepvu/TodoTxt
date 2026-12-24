<script lang="ts">
  // Rückfrage bei /del und /archive (SPEC 12.5): j bestätigt, n/Enter/Esc = Nein.
  import { onMount } from "svelte";

  let {
    title,
    preview,
    question,
    danger = false,
    onanswer,
  }: { title: string; preview: [number, string][]; question: string; danger?: boolean; onanswer: (yes: boolean) => void } =
    $props();

  let no: HTMLButtonElement;
  onMount(() => no.focus());

  function key(e: KeyboardEvent) {
    if (e.key === "j" || e.key === "J") {
      e.preventDefault();
      onanswer(true);
    } else if (["n", "N", "Escape", "Enter"].includes(e.key)) {
      e.preventDefault();
      onanswer(false);
    }
  }
</script>

<div class="backdrop">
  <div role="alertdialog" aria-modal="true" aria-labelledby="cf-title" class="dialog" tabindex="-1" onkeydown={key}>
    <h2 id="cf-title">{title}</h2>
    {#if preview.length}
      <div class="mono lines">
        {#each preview as [n, raw] (n)}<div><span class="muted">{n}</span>  {raw}</div>{/each}
      </div>
    {/if}
    <p class="muted">{question}</p>
    <div class="buttons">
      <button bind:this={no} class="btn" onclick={() => onanswer(false)}><span class="kbd">N</span> Abbrechen</button>
      <button class="btn primary" class:danger onclick={() => onanswer(true)}><span class="kbd inv">j</span> {danger ? "Löschen" : "Fortfahren"}</button>
    </div>
  </div>
</div>

<style>
  .dialog {
    width: 560px;
    padding: 28px;
    background: var(--panel2);
    border: 1px solid var(--line2);
    border-radius: 10px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    outline: none;
  }
  h2 {
    margin: 0;
    font-size: 1.3em;
  }
  .lines {
    padding: 12px 14px;
    background: var(--input);
    border: 1px solid var(--line);
    border-radius: 6px;
    font-size: 0.93em;
    overflow-wrap: anywhere;
    max-height: 50vh;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  .buttons {
    display: flex;
    gap: 12px;
    justify-content: flex-end;
  }
</style>
