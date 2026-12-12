<script lang="ts">
  // Verlauf (Strg L): letzte Befehle mit Ergebnis, wie die Ausgabe im Terminal.
  import { onMount } from "svelte";

  let { items, onclose }: { items: { line: string; result: string; ok: boolean }[]; onclose: () => void } = $props();
  let box: HTMLDivElement;
  onMount(() => box.focus());
</script>

<div class="backdrop">
  <div
    class="hist"
    role="dialog"
    aria-modal="true"
    aria-label="Verlauf"
    tabindex="-1"
    bind:this={box}
    onkeydown={(e) => {
      if (e.key === "Escape" || (e.key.toLowerCase() === "l" && (e.ctrlKey || e.metaKey))) {
        e.preventDefault();
        onclose();
      }
    }}
  >
    <h2>Verlauf</h2>
    <div class="mono log">
      {#each items as it, i (i)}
        <div><span class="muted">todo&gt;</span> <strong>{it.line}</strong></div>
        <div class:err={!it.ok} class="res">{it.result}</div>
      {:else}
        <p class="muted">Noch keine Befehle in dieser Sitzung</p>
      {/each}
    </div>
    <div class="muted small"><span class="kbd">Esc</span> schließen</div>
  </div>
</div>

<style>
  .hist {
    width: 860px;
    max-height: calc(100vh - 160px);
    padding: 22px 24px;
    background: var(--panel2);
    border: 1px solid var(--line2);
    border-radius: 10px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    outline: none;
  }
  h2 {
    margin: 0;
    font-size: 1.3em;
  }
  .log {
    overflow-y: auto;
    font-size: 0.93em;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .res {
    white-space: pre-wrap;
    margin-bottom: 8px;
    color: var(--text);
  }
  .err {
    color: var(--red);
  }
  .small {
    font-size: 0.86em;
  }
</style>
