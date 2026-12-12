<script lang="ts">
  // Eine Aufgabe als Zeile: Nr, Priorität, Text mit Tokens, Fälligkeit (SPEC 12.3).
  import type { Entry, ISODate } from "../api";
  import { dueText } from "../dates";

  let {
    entry,
    today,
    selected = false,
    focused = false,
    flash = false,
    wrap = false,
    marked = "",
    compact = false,
  }: {
    entry: Entry;
    today: ISODate;
    selected?: boolean;
    focused?: boolean;
    flash?: boolean;
    wrap?: boolean;
    marked?: "" | "edit" | "del";
    /** ohne Fälligkeitsspalte, z. B. im Kalender, wo der Tag schon feststeht */
    compact?: boolean;
  } = $props();

  const t = $derived(entry.task);
  // Text ohne +projekt/@kontext; die Tokens stehen fest am Ende (werden nicht gekürzt)
  const words = $derived(t.body.split(/\s+/).filter((w) => w && !isTag(w) && !(t.due && w.startsWith("due:"))));
  const overdue = $derived(!t.done && t.due !== null && t.due < today);

  function isTag(w: string) {
    return w.length > 1 && (w.startsWith("+") || w.startsWith("@"));
  }
  function prioClass(p: string | null) {
    return p === "A" ? "pa" : p === "B" ? "pb" : p === "C" ? "pc" : "";
  }
</script>

<div
  class="row"
  class:compact
  class:selected
  class:focused
  class:flash
  class:done={t.done}
  class:edit={marked === "edit"}
  class:del={marked === "del"}
  aria-selected={selected}
  role="option"
>
  <span class="mono num">{entry.num ?? ""}</span>
  <span class="mono prio {prioClass(t.priority)}">{t.done ? "x" : t.priority ? `(${t.priority})` : ""}</span>
  <span class="text" class:wrap>
    <span class="words" class:wrap>
      {#each words as w, i (i)}
        {#if w.startsWith("due:")}<span class:overdue>{w}</span>{:else}{w}{/if}{" "}
      {/each}
    </span>
    {#each t.projects as p (p)}<span class="pj">{p}</span>{/each}
    {#each t.contexts as c (c)}<span class="cx">{c}</span>{/each}
  </span>
  {#if !compact}<span class="due" class:overdue class:muted={!t.due}>
    {#if t.done}{t.completed ? `erledigt ${t.completed.slice(8, 10)}.${t.completed.slice(5, 7)}.` : ""}{:else if t.due}{dueText(t.due, today)}{:else}–{/if}
  </span>{/if}
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: 2.6em 2.4em minmax(0, 1fr) 9.5em;
    align-items: center;
    gap: 8px;
    min-height: 2.4em;
    padding: 0 12px;
    border-radius: 6px;
  }
  .row.compact {
    grid-template-columns: 2.6em 2.4em minmax(0, 1fr);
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
  .text {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .text.wrap {
    flex-wrap: wrap;
    padding: 4px 0;
  }
  .words {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .words.wrap {
    white-space: normal;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .text > :global(.pj),
  .text > :global(.cx) {
    flex-shrink: 0;
  }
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
