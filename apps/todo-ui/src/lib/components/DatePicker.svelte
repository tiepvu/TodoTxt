<script lang="ts">
  // Datumswähler nach due: + Tab (SPEC 12.4): komplett per Tastatur.
  import { onMount } from "svelte";
  import { api, type ISODate } from "../api";
  import { addDays, addMonths, label, MONTHS, monthGrid, diffDays } from "../dates";

  let {
    start,
    today,
    onpick,
    oncancel,
    passive = false,
    marked = true,
  }: {
    start: ISODate;
    today: ISODate;
    onpick: (d: ISODate) => void;
    oncancel: () => void;
    /** Nur anzeigen, ohne Fokus: erscheint beim Tippen von due: (SPEC 12.4) */
    passive?: boolean;
    /** Tag hervorheben (false, solange der getippte Wert kein Datum ergibt) */
    marked?: boolean;
  } = $props();

  // Startwert einmal übernehmen; danach wählt der Benutzer
  // svelte-ignore state_referenced_locally
  let sel = $state(start);
  let counts = $state<Map<ISODate, number>>(new Map());
  let box: HTMLDivElement;
  let digits = "";
  let digitTimer: ReturnType<typeof setTimeout> | undefined;

  const year = $derived(Number(sel.slice(0, 4)));
  const month = $derived(Number(sel.slice(5, 7)));
  const grid = $derived(monthGrid(year, month));

  $effect(() => {
    const y = year,
      m = month;
    api.month(y, m).then((rows) => (counts = new Map(rows))).catch(() => (counts = new Map()));
  });

  onMount(() => {
    if (!passive) box.focus();
  });

  // Ohne Fokus folgt der Kalender dem getippten Wert
  $effect(() => {
    if (passive) sel = start;
  });

  function key(e: KeyboardEvent) {
    const moves: Record<string, () => ISODate> = {
      ArrowLeft: () => addDays(sel, -1),
      ArrowRight: () => addDays(sel, 1),
      ArrowUp: () => addDays(sel, -7),
      ArrowDown: () => addDays(sel, 7),
      PageUp: () => addMonths(sel, -1),
      PageDown: () => addMonths(sel, 1),
      h: () => today,
    };
    if (moves[e.key]) {
      e.preventDefault();
      sel = moves[e.key]();
    } else if (e.key === "Enter") {
      e.preventDefault();
      onpick(sel);
    } else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      oncancel();
    } else if (/^\d$/.test(e.key)) {
      e.preventDefault();
      clearTimeout(digitTimer);
      digits = (digits + e.key).slice(-2);
      const day = Number(digits);
      const last = new Date(Date.UTC(year, month, 0)).getUTCDate();
      if (day >= 1 && day <= last) sel = `${sel.slice(0, 8)}${String(day).padStart(2, "0")}`;
      digitTimer = setTimeout(() => (digits = ""), 900);
    }
  }

  const info = $derived.by(() => {
    const n = diffDays(sel, today);
    const rel = n === 0 ? "heute" : n === 1 ? "morgen" : n > 0 ? `in ${n} Tagen` : `vor ${-n} Tagen`;
    const c = counts.get(sel) ?? 0;
    return `${rel}${c ? ` · ${c} fällig` : ""}`;
  });
</script>

<!-- Ohne Fokus: Mausklick darf der Befehlszeile den Fokus nicht nehmen -->
<div class="picker" class:passive role="dialog" aria-label="Fälligkeit wählen" tabindex="-1" bind:this={box} onkeydown={key}
  onmousedown={(e) => passive && e.preventDefault()}>
  <div class="head">
    <strong>{MONTHS[month - 1]} {year}</strong>
    <span class="kbd">Bild ↑ ↓</span>
  </div>
  <div class="grid" role="grid">
    {#each ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] as wd (wd)}<div class="wd">{wd}</div>{/each}
    {#each grid as d (d)}
      <button
        class="d mono"
        class:out={Number(d.slice(5, 7)) !== month}
        class:today={d === today}
        class:sel={marked && d === sel}
        tabindex="-1"
        aria-pressed={d === sel}
        onclick={() => onpick(d)}
      >
        <span>{Number(d.slice(8))}</span>
        {#if counts.get(d)}<span class="dot" class:red={d < today}></span>{/if}
      </button>
    {/each}
  </div>
  {#if marked}
    <div class="foot"><strong>{label(sel)}{sel.slice(0, 4)}</strong><span class="muted">{info}</span></div>
  {:else}
    <div class="foot muted">Noch kein Datum – weitertippen, z. B. fr, 3d, 24</div>
  {/if}
  <div class="keys">
    {#if passive}
      <span><span class="kbd">Tab</span> im Kalender wählen</span>
      <span><span class="kbd">Esc</span> ausblenden</span>
    {:else}
      <span><span class="kbd">Enter</span> einsetzen</span>
      <span><span class="kbd">Esc</span> zurück</span>
      <span><span class="kbd">h</span> heute</span>
      <span><span class="kbd">1–31</span> Tag</span>
    {/if}
  </div>
</div>

<style>
  .picker {
    position: absolute;
    left: 280px;
    bottom: 96px;
    width: 344px;
    padding: 16px;
    background: var(--panel2);
    border: 1px solid var(--blue);
    border-radius: 10px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    gap: 10px;
    z-index: 20;
    outline: none;
  }
  .picker.passive {
    border-color: var(--line2);
  }
  .head,
  .foot {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
  }
  .wd {
    font-size: 0.8em;
    color: var(--muted);
    text-align: center;
  }
  .d {
    all: unset;
    box-sizing: border-box;
    height: 38px;
    border-radius: 6px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    cursor: pointer;
    font-size: 0.93em;
  }
  .d.out {
    color: var(--faint);
  }
  .d.today {
    border: 1px solid var(--green);
    color: var(--green);
    font-weight: 700;
  }
  .d.sel {
    background: var(--blue);
    color: var(--on-blue);
    font-weight: 700;
  }
  .dot {
    width: 4px;
    height: 4px;
    border-radius: 2px;
    background: var(--blue);
  }
  .d.sel .dot {
    background: var(--on-blue);
  }
  .dot.red {
    background: var(--red);
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 14px;
    font-size: 0.86em;
    color: var(--muted);
    border-top: 1px solid var(--line);
    padding-top: 10px;
  }
</style>
