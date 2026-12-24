<script lang="ts">
  // Eine Aufgabe als Zeile: Nr, Priorität, Text mit Tokens, Fälligkeit (SPEC 12.3).
  import { tick } from "svelte";
  import type { Entry, ISODate } from "../api";
  import { dueText, numeric } from "../dates";

  let {
    entry,
    today,
    selected = false,
    focused = false,
    flash = false,
    marked = "",
    compact = false,
    created = false,
    onselect,
    onedit,
  }: {
    entry: Entry;
    today: ISODate;
    selected?: boolean;
    focused?: boolean;
    flash?: boolean;
    marked?: "" | "edit" | "del";
    /** ohne Fälligkeitsspalte, z. B. im Kalender, wo der Tag schon feststeht */
    compact?: boolean;
    /** mit Spalte für das Erstelldatum (Ansicht Liste) */
    created?: boolean;
    /** Klick */
    onselect: () => void;
    /** Doppelklick */
    onedit: () => void;
  } = $props();

  const t = $derived(entry.task);
  // Text ohne +projekt/@kontext; die Tokens stehen am Ende. due: steht in der eigenen Spalte,
  // außer bei erledigten Aufgaben – dort zeigt sie das Erledigungsdatum.
  const words = $derived(t.body.split(/\s+/).filter((w) => w && !isTag(w) && !(t.due && !t.done && w.startsWith("due:"))));
  const overdue = $derived(!t.done && t.due !== null && t.due < today);

  let row: HTMLDivElement;
  // Beim Klick nicht scrollen: Die Zeile ist schon sichtbar, und der zweite Klick
  // eines Doppelklicks träfe sonst eine andere
  let clicked = false;
  function click() {
    clicked = true;
    onselect();
    tick().then(() => (clicked = false));
  }
  function dblclick() {
    getSelection()?.removeAllRanges(); // vom Doppelklick markiertes Wort
    onedit();
  }

  // Markierte und gerade geänderte Zeilen in den sichtbaren Bereich bringen (SPEC 12.5)
  $effect(() => {
    if ((selected || flash) && !clicked) row.scrollIntoView({ block: "nearest" });
  });

  function isTag(w: string) {
    return w.length > 1 && (w.startsWith("+") || w.startsWith("@"));
  }
  function prioClass(p: string | null) {
    return p === "A" ? "pa" : p === "B" ? "pb" : p === "C" ? "pc" : "";
  }
</script>

<!-- Tasten behandelt die Seite zentral -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  bind:this={row}
  class="row"
  class:compact
  class:with-created={created}
  class:selected
  class:focused
  class:flash
  class:done={t.done}
  class:edit={marked === "edit"}
  class:del={marked === "del"}
  aria-selected={selected}
  role="option"
  tabindex="-1"
  onclick={click}
  ondblclick={dblclick}
>
  <span class="mono num">{entry.num ?? ""}</span>
  <span class="mono prio {prioClass(t.priority)}">{t.done ? "x" : t.priority ? `(${t.priority})` : ""}</span>
  <span class="text">
    {#each words as w, i (i)}{#if w.startsWith("due:")}<span class:overdue>{w}</span>{:else}{w}{/if}{" "}{/each}
    {#each t.projects as p (p)}<span class="pj">{p}</span>{" "}{/each}
    {#each t.contexts as c (c)}<span class="cx">{c}</span>{" "}{/each}
  </span>
  {#if created}<span class="created muted">{t.created ? numeric(t.created) : "–"}</span>{/if}
  {#if !compact}<span class="due" class:overdue class:muted={!t.due}>
    {#if t.done}{t.completed ? `erledigt ${t.completed.slice(8, 10)}.${t.completed.slice(5, 7)}.` : ""}{:else if t.due}{dueText(t.due, today)}{:else}–{/if}
  </span>{/if}
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: 2.6em 2.4em minmax(0, 1fr) 9.5em;
    align-items: baseline;
    align-content: center;
    gap: 8px;
    min-height: 2.4em;
    padding: 4px 12px;
    scroll-margin: 3em 0;
    cursor: default;
    outline: none;
    border-radius: 6px;
  }
  .row.compact {
    grid-template-columns: 2.6em 2.4em minmax(0, 1fr);
  }
  .row.with-created {
    grid-template-columns: 2.6em 2.4em minmax(0, 1fr) 6em 9.5em;
  }
  .row.selected {
    background: var(--sel);
  }
  .row.focused {
    outline: 2px solid var(--blue);
    outline-offset: -2px;
  }
  .row.flash {
    background: var(--green-bg);
    box-shadow: inset 0 0 0 1px var(--green-line);
  }
  .row.edit {
    background: var(--yellow-bg);
    box-shadow: inset 0 0 0 1px var(--yellow-line);
  }
  .row.del {
    background: var(--red-bg);
  }
  .row.done {
    color: var(--muted);
  }
  .num {
    color: var(--muted);
    text-align: right;
  }
  /* Immer vollständig: umbrechen statt kürzen, auch lange Wörter wie URLs */
  .text {
    min-width: 0;
    line-height: 1.6;
    overflow-wrap: anywhere;
  }
  .text > :global(.pj),
  .text > :global(.cx) {
    -webkit-box-decoration-break: clone;
    box-decoration-break: clone;
  }
  .created,
  .due {
    font-size: 0.93em;
    white-space: nowrap;
  }
  .overdue {
    color: var(--red);
  }
  .muted {
    color: var(--muted);
  }
</style>
