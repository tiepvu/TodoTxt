<script lang="ts">
  // Befehlszeile (SPEC 12.4): gleiche Syntax wie die REPL, farbige Tokens,
  // Hinweis bei relativer Fälligkeit, Datumswähler mit Tab nach due:,
  // wächst bis 4 Zeilen, gespeichert wird immer eine Zeile.
  import { api } from "../api";
  import { parse } from "../dates";

  let {
    value = $bindable(""),
    prompt = "todo>",
    mode = "normal",
    focused = false,
    error = false,
    candidates = [],
    onsubmit,
    onescape,
    onfocus,
    onpicker,
    onnotice,
  }: {
    value?: string;
    prompt?: string;
    mode?: "normal" | "edit";
    focused?: boolean;
    error?: boolean;
    candidates?: string[];
    onsubmit: (text: string) => void;
    onescape: () => void;
    onfocus: () => void;
    onpicker: (current: string) => void;
    onnotice: (text: string) => void;
  } = $props();

  let ta: HTMLTextAreaElement;
  let layer: HTMLDivElement;
  let history: string[] = [];
  let histPos = -1;
  let draft = "";
  let hint = $state("");
  let lines = $state(1);

  /** Fokus in die Befehlszeile, Cursor ans Ende. */
  export function focus() {
    if (!ta) return;
    ta.focus();
    ta.selectionStart = ta.selectionEnd = ta.value.length;
  }

  /** Ersetzt den due:-Wert vor dem Cursor durch das gewählte Datum. */
  export function insertDue(date: string) {
    const pos = ta.selectionStart;
    const before = value.slice(0, pos).replace(/due:\S*$/, `due:${date}`);
    value = before + (value.slice(pos).startsWith(" ") ? "" : " ") + value.slice(pos).replace(/^\S*/, "").trimStart();
    queueMicrotask(() => {
      ta.focus();
      ta.selectionStart = ta.selectionEnd = before.length + 1;
      update();
    });
  }

  export function remember(line: string) {
    if (line.trim() && history[history.length - 1] !== line) history.push(line);
    histPos = -1;
  }

  function esc(s: string) {
    return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }

  // Farbige Darstellung hinter dem Textfeld – gleiche Zeichen, gleiche Breite
  const highlighted = $derived.by(() => {
    let out = "";
    const m = value.match(/^(x )|^\(([A-Z])\)(?= )/);
    let rest = value;
    if (m?.[1]) {
      out += `<span class="mu">x </span>`;
      rest = value.slice(2);
    } else if (m?.[2]) {
      const c = m[2] === "A" ? "pa" : m[2] === "B" ? "pb" : m[2] === "C" ? "pc" : "";
      out += `<span class="${c}">(${m[2]})</span>`;
      rest = value.slice(3);
    }
    out += rest
      .split(/(\s+)/)
      .map((w) => {
        if (/^\s+$/.test(w) || w === "") return esc(w);
        if (w.length > 1 && w.startsWith("+")) return `<span class="tb">${esc(w)}</span>`;
        if (w.length > 1 && w.startsWith("@")) return `<span class="tc">${esc(w)}</span>`;
        if (w.startsWith("due:")) return `<span class="tg">${esc(w)}</span>`;
        return esc(w);
      })
      .join("");
    // Leerzeile am Ende sichtbar machen, damit die Höhe stimmt
    return out + "​";
  });

  async function update() {
    const lh = parseFloat(getComputedStyle(ta).lineHeight) || 22;
    lines = Math.max(1, Math.round((layer.scrollHeight - 16) / lh));
    const before = value.slice(0, ta.selectionStart);
    const m = before.match(/(?:^|\s)due:(\S+)$/);
    if (m && ta.selectionStart === value.length && !/^\d{4}-\d{2}-\d{2}$/.test(m[1])) {
      const d = await api.resolveDue(m[1]).catch(() => null);
      hint = d ? `due:${m[1]} → ${shortDate(d)}` : "";
    } else {
      hint = "";
    }
  }

  function shortDate(d: string) {
    const x = parse(d);
    const wd = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"][x.getUTCDay()];
    return `${wd} ${d.slice(8, 10)}.${d.slice(5, 7)}.${d.slice(0, 4)}`;
  }

  function onKey(e: KeyboardEvent) {
    const lh = parseFloat(getComputedStyle(ta).lineHeight) || 22;
    const singleLine = ta.scrollHeight <= lh * 1.5 + 18;
    if (e.key === "Enter") {
      e.preventDefault(); // Umschalt+Enter fügt keinen Zeilenumbruch ein
      if (!e.shiftKey) onsubmit(value);
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      onescape();
      return;
    }
    if (e.key === "Tab") {
      e.preventDefault();
      const before = value.slice(0, ta.selectionStart);
      const due = before.match(/(?:^|\s)due:(\S*)$/);
      if (due) {
        onpicker(due[1]);
        return;
      }
      const word = before.match(/(\S+)$/)?.[1];
      if (!word) return;
      const pool = before.trimStart() === word && word.startsWith("/") ? candidates.filter((c) => c.startsWith("/")) : candidates;
      const hit = pool.find((c) => c.toLowerCase().startsWith(word.toLowerCase()) && c.length > word.length);
      if (hit) {
        const pos = ta.selectionStart;
        value = value.slice(0, pos - word.length) + hit + " " + value.slice(pos);
        queueMicrotask(() => (ta.selectionStart = ta.selectionEnd = pos - word.length + hit.length + 1));
      }
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "u") {
      e.preventDefault();
      value = "";
      return;
    }
    if (mode === "normal" && e.key === "ArrowUp" && (singleLine || ta.selectionStart === 0) && history.length) {
      e.preventDefault();
      if (histPos === -1) {
        draft = value;
        histPos = history.length;
      }
      histPos = Math.max(0, histPos - 1);
      value = history[histPos];
      return;
    }
    if (mode === "normal" && e.key === "ArrowDown" && histPos !== -1 && (singleLine || ta.selectionStart === value.length)) {
      e.preventDefault();
      histPos += 1;
      if (histPos >= history.length) {
        histPos = -1;
        value = draft;
      } else {
        value = history[histPos];
      }
    }
  }

  function onPaste(e: ClipboardEvent) {
    const text = e.clipboardData?.getData("text") ?? "";
    if (!/[\r\n]/.test(text)) return;
    e.preventDefault();
    const n = text.split(/\r?\n/).filter((l) => l.trim()).length;
    const flat = text.replace(/\s*[\r\n]+\s*/g, " ").trim();
    const s = ta.selectionStart;
    value = value.slice(0, s) + flat + value.slice(ta.selectionEnd);
    onnotice(`${n} Zeilen zu einer zusammengefügt`);
  }

  $effect(() => {
    void value;
    queueMicrotask(update);
  });
</script>

<div class="bar" class:edit={mode === "edit"}>
  <label for="cmd" class="mono prompt" class:editp={mode === "edit"}>{prompt}</label>
  <div class="field" class:focused class:error class:editf={mode === "edit"} style="max-height: calc(4 * 1.6em + 18px)">
    <div class="layer mono" bind:this={layer} aria-hidden="true">{@html highlighted}</div>
    <textarea
      id="cmd"
      class="mono"
      rows="1"
      spellcheck="false"
      autocomplete="off"
      placeholder={mode === "edit" ? "" : "Freitext erfasst eine Aufgabe · / für Befehle"}
      bind:this={ta}
      bind:value
      onkeydown={onKey}
      onpaste={onPaste}
      onfocus={onfocus}
      onscroll={() => (layer.style.transform = `translateY(${-ta.scrollTop}px)`)}
      oninput={() => (histPos = -1)}
      aria-invalid={error}
    ></textarea>
  </div>
  {#if hint || lines > 1}
    <div class="side">
      {#if hint}<span class="mono hint">{hint}</span>{/if}
      {#if lines > 1}<span class="muted small">{Math.min(lines, 4)} von max. 4 Zeilen · gespeichert als 1 Zeile</span>{/if}
    </div>
  {/if}
</div>

<style>
  .bar {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 10px 16px;
    border-top: 1px solid var(--line);
    background: var(--bg);
  }
  .prompt {
    color: var(--muted);
    line-height: calc(1.6em + 18px);
    white-space: nowrap;
  }
  .editp {
    color: var(--yellow);
    font-weight: 700;
  }
  .field {
    flex: 1;
    min-width: 0;
    position: relative;
    overflow: hidden;
    background: var(--input);
    border: 1px solid var(--line);
    border-radius: 6px;
  }
  .field.focused {
    border-color: var(--blue);
    outline: 2px solid var(--blue-ring);
  }
  .field.editf {
    border-color: var(--yellow);
    outline: 2px solid var(--yellow-ring);
  }
  .field.error {
    border-color: var(--red);
    outline: 2px solid var(--red-ring);
  }
  .layer,
  textarea {
    box-sizing: border-box;
    margin: 0;
    padding: 8px 12px;
    font-size: 1em;
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: break-word;
    word-break: normal;
    letter-spacing: 0;
  }
  .layer {
    color: var(--text);
    pointer-events: none;
    min-height: calc(1.6em + 16px);
  }
  textarea {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    resize: none;
    border: 0;
    background: transparent;
    color: transparent;
    caret-color: var(--strong);
    outline: none;
    overflow-y: auto;
  }
  textarea::placeholder {
    color: var(--muted);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-top: 9px;
    max-width: 260px;
  }
  .hint {
    color: var(--green);
    font-size: 0.93em;
    white-space: nowrap;
  }
  .small {
    font-size: 0.86em;
  }
</style>
