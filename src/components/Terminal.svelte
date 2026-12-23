<script lang="ts">
  import { app, dev } from '../lib/store.svelte';
  import { term, exec, prompt, getHistory, openTerminal } from '../lib/terminal.svelte';
  import { ICONS, TYPES } from '../lib/devices';
  import { tick } from 'svelte';

  let input = $state('');
  let inputEl: HTMLInputElement | undefined = $state();
  let screenEl: HTMLDivElement | undefined = $state();
  let histIdx = -1;
  // Window position: offset from the default spot (bottom right of the canvas), changed by dragging the title bar.
  let off = $state({ x: 0, y: 0 });
  let drag: { sx: number; sy: number; ox: number; oy: number } | null = null;

  const d = $derived(dev(term.devId));
  const lines = $derived(term.screens[term.devId] ?? []);

  // Close if the device is deleted.
  $effect(() => { if (term.open && !d) term.open = false; });
  // Keep the newest output in view, and focus the prompt when opened or switched.
  $effect(() => { lines.length; term.devId; tick().then(() => screenEl && (screenEl.scrollTop = screenEl.scrollHeight)); });
  $effect(() => { if (term.open) { term.devId; tick().then(() => inputEl?.focus()); } });

  async function submit() {
    const line = input; input = ''; histIdx = -1;
    await exec(term.devId, line);
    inputEl?.focus();
  }
  function onKey(e: KeyboardEvent) {
    const h = getHistory();
    if (e.key === 'Enter') { e.preventDefault(); submit(); }
    else if (e.key === 'ArrowUp' && h.length) { e.preventDefault(); histIdx = histIdx < 0 ? h.length - 1 : Math.max(0, histIdx - 1); input = h[histIdx]; }
    else if (e.key === 'ArrowDown' && histIdx >= 0) { e.preventDefault(); histIdx++; if (histIdx >= h.length) { histIdx = -1; input = ''; } else input = h[histIdx]; }
    else if (e.key === 'Escape') term.open = false;
    else if (e.key === 'l' && e.ctrlKey) { e.preventDefault(); term.screens[term.devId] = []; }
  }
  /** Pasting several lines runs them one after another, so a saved configuration can be pasted in. */
  async function onPaste(e: ClipboardEvent) {
    const lines = (e.clipboardData?.getData('text') ?? '').split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
    if (lines.length < 2) return;
    e.preventDefault();
    const id = term.devId;
    lines[0] = input + lines[0]; input = ''; histIdx = -1;
    for (const l of lines) await exec(id, l);
    tick().then(() => inputEl?.focus());
  }
  function down(e: PointerEvent) {
    if ((e.target as Element).closest('select,button')) return;
    drag = { sx: e.clientX, sy: e.clientY, ox: off.x, oy: off.y };
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) { if (drag) off = { x: drag.ox + e.clientX - drag.sx, y: drag.oy + e.clientY - drag.sy }; }
  function up() { drag = null; }
</script>

{#if term.open && d}
  <div class="term" style="transform:translate({off.x}px,{off.y}px)" role="dialog" aria-label="Terminal">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="tbar" onpointerdown={down} onpointermove={move} onpointerup={up}>
      <svg viewBox="0 0 32 32" width="16" height="16" style="color:{TYPES[d.type].color}">{@html ICONS[d.type]}</svg>
      <select value={term.devId} onchange={(e) => openTerminal((e.target as HTMLSelectElement).value)} aria-label="Device">
        {#each app.net.devices as x (x.id)}<option value={x.id}>{x.name}</option>{/each}
      </select>
      <span class="tag">terminal</span>
      <span class="sp"></span>
      <button class="x" title="Clear (Ctrl+L)" onclick={() => (term.screens[term.devId] = [])}>Clear</button>
      <button class="x" title="Close (Esc)" aria-label="Close terminal" onclick={() => (term.open = false)}>✕</button>
    </div>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="screen" bind:this={screenEl} onclick={() => window.getSelection()?.isCollapsed && inputEl?.focus()}>
      {#each lines as l}<div class="l-{l.cls}">{l.text || ' '}</div>{/each}
      <div class="in">
        <span class="p">{prompt(d)}</span>
        <input bind:this={inputEl} bind:value={input} onkeydown={onKey} onpaste={onPaste} spellcheck="false" autocomplete="off" disabled={term.busy} aria-label="Command" />
      </div>
    </div>
  </div>
{/if}

<style>
  .term {
    position: fixed; right: 346px; bottom: 12px; width: min(600px, calc(100vw - 480px)); height: 340px;
    display: flex; flex-direction: column; z-index: 8;
    background: color-mix(in srgb, var(--panel) 94%, transparent); backdrop-filter: blur(10px);
    border: 1px solid var(--border); border-radius: 12px; box-shadow: var(--shadow); overflow: hidden;
  }
  .tbar { display: flex; align-items: center; gap: 8px; padding: 6px 8px 6px 12px; border-bottom: 1px solid var(--border); background: var(--panel-2); cursor: grab; user-select: none; }
  .tbar:active { cursor: grabbing; }
  .tbar select { width: auto; flex: 0 0 auto; background: transparent; border: 1px solid transparent; color: var(--text); font-weight: 600; padding: 2px 4px; border-radius: 6px; }
  .tbar select:hover { border-color: var(--border); }
  .tbar .tag { color: var(--faint); font-size: 11px; text-transform: uppercase; letter-spacing: 1px; }
  .sp { flex: 1; }
  .x { background: none; border: 1px solid transparent; color: var(--muted); border-radius: 6px; padding: 2px 8px; cursor: pointer; font-size: 12px; }
  .x:hover { border-color: var(--border); color: var(--text); }
  .screen { flex: 1; overflow: auto; padding: 10px 14px; font: 12.5px/1.55 "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; white-space: pre-wrap; cursor: text; }
  .screen .l-out { color: var(--text); }
  .screen .l-ok { color: var(--ok); }
  .screen .l-bad { color: var(--bad); }
  .screen .l-hint { color: var(--warn); opacity: .9; }
  .screen .l-head { color: var(--muted); }
  .screen .l-prompt { color: var(--accent); margin-top: 6px; }
  .in { display: flex; gap: 8px; align-items: center; margin-top: 6px; }
  .in .p { color: var(--accent); white-space: nowrap; }
  .in input { flex: 1; background: transparent; border: 0; outline: 0; color: var(--text); font: inherit; padding: 0; }
</style>
