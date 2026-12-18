<script lang="ts">
  import Canvas from './components/Canvas.svelte';
  import Inspector from './components/Inspector.svelte';
  import LabPanel from './components/LabPanel.svelte';
  import LabPicker from './components/LabPicker.svelte';
  import HopList from './components/HopList.svelte';
  import { sim, start as stepThrough, close as closeSim, toggle as simToggle, next as simNext, back as simBack, checkStale } from './lib/sim.svelte';
  import Terminal from './components/Terminal.svelte';
  import { openTerminal } from './lib/terminal.svelte';
  import AskDialog from './components/AskDialog.svelte';
  import Shortcuts from './components/Shortcuts.svelte';
  import { lab, recheck, restoreLab } from './lib/lab.svelte';
  import {
    app, doc, hist, addDevice, setMode, removeSelected, clearAll, loadExample, sendPing, setTheme, setMinimap,
    undo, redo, copySelection, cutSelection, paste, duplicate, selectAll, selectNone, selectedIds, nudge,
  } from './lib/store.svelte';
  import { newDoc, openDoc, openDropped, saveDoc } from './lib/files';
  import { ask } from './lib/dialog.svelte';
  import { ICONS, TYPES } from './lib/devices';
  import { validIp } from './lib/ip';
  import { engineName, isDesktop, warmUp } from './lib/engine';
  import type { Kind } from './lib/types';
  import { onMount, tick } from 'svelte';

  let canvas: ReturnType<typeof Canvas>;
  let logEl = $state<HTMLDivElement>();
  let menu = $state(false);
  let help = $state(false);
  const kinds: Kind[] = ['pc', 'server', 'switch', 'router'];
  const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
  const MOD = mac ? '⌘' : 'Ctrl+';

  const sources = $derived(app.net.devices.filter((d) => d.type !== 'switch'));
  const knownIps = $derived(app.net.devices.flatMap((d) => Object.values(d.ifaces).filter((f) => validIp(f.ip)).map((f) => ({ ip: f.ip.trim(), name: d.name }))));

  // Keep the ping source valid as devices come and go.
  $effect(() => { if (!sources.some((d) => d.id === app.ping.from)) app.ping.from = sources[0]?.id ?? ''; });
  // Flag a step-through run as out of date once the network is edited.
  $effect(() => { if (!sim.open) return; $state.snapshot(app.net); checkStale(); });
  function ping() { closeSim(); sendPing(); }
  // Auto-scroll the log.
  $effect(() => { app.logs.length; tick().then(() => logEl && (logEl.scrollTop = logEl.scrollHeight)); });
  // Window title shows the open file and a dot for unsaved changes.
  $effect(() => {
    const t = `${doc.dirty ? '• ' : ''}${doc.name} · Wirebench`;
    document.title = t;
    if (isDesktop) import('@tauri-apps/api/window').then((m) => m.getCurrentWindow().setTitle(t)).catch(() => {});
  });

  onMount(() => { setTheme(app.theme); warmUp(); restoreLab(); requestAnimationFrame(() => canvas.fit()); });

  // Re-check lab goals whenever anything in the network changes (snapshot reads it deeply).
  let checkT: ReturnType<typeof setTimeout>;
  $effect(() => { if (!lab.def) return; $state.snapshot(app.net); clearTimeout(checkT); checkT = setTimeout(recheck, 250); });
  // Fit the canvas to a freshly opened lab.
  $effect(() => { lab.def?.id; requestAnimationFrame(() => canvas?.fit()); });
  const labDone = $derived(lab.results.filter((r) => r.ok).length);

  function afterOpen(r: { view?: { x: number; y: number; z: number } } | null) {
    if (!r) return;
    requestAnimationFrame(() => { if (r.view) app.view = r.view; else canvas.fit(); });
  }
  const cmd = {
    new: async () => { menu = false; if (await newDoc()) requestAnimationFrame(() => canvas.fit()); },
    open: async () => { menu = false; afterOpen(await openDoc()); },
    save: (as = false) => { menu = false; saveDoc(as); },
    example: () => { menu = false; loadExample(); requestAnimationFrame(() => canvas.fit()); },
    clear: () => { menu = false; clearAll(); },
    paste: () => { paste(); tick().then(() => canvas.reveal(selectedIds())); },
    duplicate: () => { duplicate(); tick().then(() => canvas.reveal(selectedIds())); },
  };

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    const mod = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
    if (ask.open) return;
    // File shortcuts work everywhere, even while typing in a field.
    if (mod && !e.altKey && (k === 's' || k === 'o' || (k === 'n' && isDesktop))) {
      e.preventDefault();
      if (k === 's') cmd.save(e.shiftKey); else if (k === 'o') cmd.open(); else cmd.new();
      return;
    }
    if (lab.picker) return;
    if (t.matches('input,select,textarea')) { if (e.key === 'Enter' && t.id === 'pingTo') ping(); return; }
    if (sim.open && !mod) {
      if (k === 'p') { simToggle(); e.preventDefault(); return; }
      if (e.key === 'ArrowRight') { simNext(); e.preventDefault(); return; }
      if (e.key === 'ArrowLeft') { simBack(); e.preventDefault(); return; }
      if (e.key === 'Escape' && !app.pick) { closeSim(); return; }
    }
    if (help && e.key === 'Escape') { help = false; return; }
    if (mod) {
      const run = (f: () => void) => { e.preventDefault(); f(); };
      if (k === 'z' && !e.shiftKey) return run(undo);
      if ((k === 'z' && e.shiftKey) || k === 'y') return run(redo);
      if (k === 'c') return run(() => copySelection());
      if (k === 'x') return run(cutSelection);
      if (k === 'v') return run(cmd.paste);
      if (k === 'd') return run(cmd.duplicate);
      if (k === 'a') return run(selectAll);
      if (k === '=' || k === '+') return run(() => canvas.zoomBy(1.2));
      if (k === '-') return run(() => canvas.zoomBy(1 / 1.2));
      if (k === '0') return run(() => canvas.zoomTo(1));
      return;
    }
    if (e.altKey) return;
    const arrows: Record<string, [number, number]> = { arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, -1], arrowdown: [0, 1] };
    if (arrows[k] && selectedIds().length) {
      const step = e.shiftKey ? 24 : 4; e.preventDefault();
      return nudge(arrows[k][0] * step, arrows[k][1] * step);
    }
    if (e.key === 'Delete' || e.key === 'Backspace') { removeSelected(); e.preventDefault(); }
    else if (k === 'c') setMode('connect');
    else if (k === 'v') setMode('select');
    else if (k === 'f') canvas.fit();
    else if (k === 'm') setMinimap(!app.minimap);
    else if (k === 't' && app.sel?.kind === 'dev') { openTerminal(app.sel.id); e.preventDefault(); }
    else if (e.key === '?') help = !help;
    else if (e.key === 'Escape') { if (app.pick) app.pick = null; else if (app.mode === 'connect') setMode('select'); else selectNone(); }
  }
  function paletteClick(k: Kind) { const w = canvas.centerWorld(160); addDevice(k, w.x, w.y); }
  async function onFile(f: File) {
    if (/\.(wblab|pdf)$/i.test(f.name)) { const { openFile } = await import('./lib/lab.svelte'); return openFile(f); }
    afterOpen(await openDropped(f));
  }
</script>

<svelte:window onkeydown={onKey} onclick={() => (menu = false)} />

<div class="app">
  <header>
    <div class="brand">
      <div class="logo"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2.2" stroke-linecap="round"><circle cx="5" cy="12" r="2.4" /><circle cx="19" cy="5" r="2.4" /><circle cx="19" cy="19" r="2.4" /><path d="M7.2 11l9.6-5M7.2 13l9.6 5" /></svg></div>
      Wirebench
    </div>
    <div class="filemenu">
      <button class="btn" class:on={menu} onclick={(e) => { e.stopPropagation(); menu = !menu; }} aria-haspopup="menu" aria-expanded={menu}>File
        <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" style="margin-left:4px"><path d="M6 9l6 6 6-6" /></svg></button>
      {#if menu}
        <div class="menu" role="menu">
          <button role="menuitem" onclick={cmd.new}>New network{#if isDesktop}<kbd>{MOD}N</kbd>{/if}</button>
          <button role="menuitem" onclick={cmd.open}>Open…<kbd>{MOD}O</kbd></button>
          <hr />
          <button role="menuitem" onclick={() => cmd.save()}>Save<kbd>{MOD}S</kbd></button>
          <button role="menuitem" onclick={() => cmd.save(true)}>Save as…<kbd>{mac ? '⇧⌘S' : 'Ctrl+Shift+S'}</kbd></button>
          <hr />
          <button role="menuitem" onclick={cmd.example}>Load example network</button>
          <button role="menuitem" onclick={cmd.clear} disabled={!app.net.devices.length}>Clear canvas</button>
        </div>
      {/if}
    </div>
    <div class="docname" title={doc.path ?? 'Not saved to a file yet'}>{doc.name}{#if doc.dirty}<span class="dirty" title="Unsaved changes"></span>{/if}</div>
    <div class="histbtns">
      <button class="btn icon" disabled={!hist.undo} onclick={undo} title="Undo ({MOD}Z)" aria-label="Undo">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 14L4 9l5-5" /><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11" /></svg></button>
      <button class="btn icon" disabled={!hist.redo} onclick={redo} title="Redo ({mac ? '⇧⌘Z' : 'Ctrl+Y'})" aria-label="Redo">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 14l5-5-5-5" /><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13" /></svg></button>
    </div>
    <div class="seg">
      <button class:on={app.mode === 'select'} onclick={() => setMode('select')}>Select <kbd>V</kbd></button>
      <button class:on={app.mode === 'connect'} onclick={() => setMode('connect')}>Cable <kbd>C</kbd></button>
    </div>
    <div class="spacer"></div>
    <span class="engine"><span class="dot" style="background:var(--ok)"></span>{engineName}</span>
    {#if lab.def && !lab.open}
      <button class="btn labchip" onclick={() => (lab.open = true)} title="Show the lab panel"><span class="dot" style="background:{lab.completed ? 'var(--ok)' : 'var(--warn)'}"></span>{lab.def.title} · {labDone}/{lab.def.goals.length}</button>
    {/if}
    <button class="btn" class:on={lab.picker} onclick={() => (lab.picker = true)}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" style="vertical-align:-2px;margin-right:5px"><path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15H6.5A2.5 2.5 0 0 0 4 20.5z" /><path d="M4 20.5A2.5 2.5 0 0 0 6.5 23H20v-5" /><path d="M9 8h7M9 11.5h5" /></svg>Labs</button>
    <button class="btn icon" onclick={() => (help = true)} title="Keyboard shortcuts (?)" aria-label="Keyboard shortcuts">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><rect x="2" y="6" width="20" height="12" rx="2.5" /><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10" /></svg></button>
    <button class="btn icon" title="Toggle light / dark" aria-label="Toggle theme" onclick={() => setTheme(app.theme === 'dark' ? 'light' : 'dark')}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z" /></svg>
    </button>
  </header>

  <div class="main" class:withlab={lab.open}>
    <div class="palette">
      <div class="label">Devices</div>
      {#each kinds as k}
        <div class="tool" draggable="true" role="button" tabindex="0" title="Drag onto canvas, or click"
          ondragstart={(e) => e.dataTransfer?.setData('text/wb-type', k)} onclick={() => paletteClick(k)} onkeydown={(e) => e.key === 'Enter' && paletteClick(k)}>
          <svg viewBox="0 0 32 32" style="color:{TYPES[k].color}">{@html ICONS[k]}</svg>{TYPES[k].label}
        </div>
      {/each}
    </div>

    {#if lab.open}<LabPanel />{/if}

    <div class="center">
      <Canvas bind:this={canvas} onfile={onFile} />
      <div class="log">
        <div class="bar">
          <button class="logtab" class:on={sim.tab === 'log'} onclick={() => (sim.tab = 'log')}>Event log</button>
          <button class="logtab" class:on={sim.tab === 'hops'} onclick={() => (sim.tab = 'hops')}>Packet hops{#if sim.steps.length}<span class="count">{sim.steps.length}</span>{/if}</button>
          {#if sim.tab === 'log'}<button class="btn" onclick={() => (app.logs = [])}>Clear</button>{/if}
        </div>
        {#if sim.tab === 'log'}
          <div id="logList" bind:this={logEl}>
            {#each app.logs as l}<div><span class="t">{l.t}</span><span class={l.cls}>{l.msg}</span></div>{/each}
          </div>
        {:else}<HopList />{/if}
      </div>
    </div>

    <aside>
      <div class="card">
        <h3>Send ping</h3>
        <div class="field"><label for="pingFrom">From</label>
          <select id="pingFrom" bind:value={app.ping.from}>
            {#each sources as d (d.id)}<option value={d.id}>{d.name}{d.type !== 'router' && validIp(d.ifaces.eth0.ip) ? ` (${d.ifaces.eth0.ip.trim()})` : ''}</option>
            {:else}<option value="">No PCs or routers yet</option>{/each}
          </select></div>
        <div class="field"><label for="pingTo">To (IP address)</label>
          <input id="pingTo" type="text" class="mono" placeholder="e.g. 192.168.1.11" list="ipList" bind:value={app.ping.to} />
          <datalist id="ipList">{#each knownIps as k}<option value={k.ip}>{k.name}</option>{/each}</datalist></div>
        <div class="pingbtns">
          <button class="btn primary" disabled={app.busy} onclick={ping}>Send ping</button>
          <button class="btn" disabled={app.busy} onclick={() => stepThrough()} title="Follow the packet one hop at a time">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 5v14M10 6l9 6-9 6z" /></svg>Step through</button>
        </div>
      </div>
      <Inspector />
    </aside>
  </div>
</div>
<Terminal />
{#if lab.picker}<LabPicker />{/if}
{#if help}<Shortcuts {MOD} {mac} onclose={() => (help = false)} />{/if}
{#if ask.open}<AskDialog />{/if}
<div class="toast" class:show={!!app.toast}>{app.toast}</div>
