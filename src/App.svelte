<script lang="ts">
  import Canvas from './components/Canvas.svelte';
  import Inspector from './components/Inspector.svelte';
  import LabPanel from './components/LabPanel.svelte';
  import LabPicker from './components/LabPicker.svelte';
  import Terminal from './components/Terminal.svelte';
  import { openTerminal } from './lib/terminal.svelte';
  import { lab, recheck, restoreLab } from './lib/lab.svelte';
  import { app, addDevice, setMode, removeSelected, clearAll, loadExample, replaceNet, sendPing, setTheme, log, toast } from './lib/store.svelte';
  import { ICONS, TYPES } from './lib/devices';
  import { validIp } from './lib/ip';
  import { engineName, warmUp } from './lib/engine';
  import type { Kind } from './lib/types';
  import { onMount, tick } from 'svelte';

  let canvas: ReturnType<typeof Canvas>;
  let fileIn: HTMLInputElement;
  let logEl: HTMLDivElement;
  const kinds: Kind[] = ['pc', 'server', 'switch', 'router'];

  const sources = $derived(app.net.devices.filter((d) => d.type !== 'switch'));
  const knownIps = $derived(app.net.devices.flatMap((d) => Object.values(d.ifaces).filter((f) => validIp(f.ip)).map((f) => ({ ip: f.ip.trim(), name: d.name }))));

  // Keep the ping source valid as devices come and go.
  $effect(() => { if (!sources.some((d) => d.id === app.ping.from)) app.ping.from = sources[0]?.id ?? ''; });
  // Auto-scroll the log.
  $effect(() => { app.logs.length; tick().then(() => logEl && (logEl.scrollTop = logEl.scrollHeight)); });

  onMount(() => { setTheme(app.theme); warmUp(); restoreLab(); requestAnimationFrame(() => canvas.fit()); });

  // Re-check lab goals whenever anything in the network changes (snapshot reads it deeply).
  let checkT: ReturnType<typeof setTimeout>;
  $effect(() => { if (!lab.def) return; $state.snapshot(app.net); clearTimeout(checkT); checkT = setTimeout(recheck, 250); });
  // Fit the canvas to a freshly opened lab.
  $effect(() => { lab.def?.id; requestAnimationFrame(() => canvas?.fit()); });
  const labDone = $derived(lab.results.filter((r) => r.ok).length);

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (lab.picker) return;
    if (t.matches('input,select,textarea')) { if (e.key === 'Enter' && t.id === 'pingTo') sendPing(); return; }
    if (e.key === 'Delete' || e.key === 'Backspace') { removeSelected(); e.preventDefault(); }
    else if (e.key === 'c' || e.key === 'C') setMode('connect');
    else if (e.key === 'v' || e.key === 'V') setMode('select');
    else if ((e.key === 't' || e.key === 'T') && app.sel?.kind === 'dev') { openTerminal(app.sel.id); e.preventDefault(); }
    else if (e.key === 'Escape') { if (app.pick) app.pick = null; else setMode('select'); }
  }
  function example() { loadExample(); requestAnimationFrame(() => canvas.fit()); }
  function exportNet() {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([JSON.stringify($state.snapshot(app.net), null, 2)], { type: 'application/json' }));
    a.download = 'network.wirebench.json'; a.click();
  }
  async function importNet(e: Event) {
    const input = e.target as HTMLInputElement, f = input.files?.[0];
    if (!f) return;
    try {
      const s = JSON.parse(await f.text());
      if (!s.devices || !s.links) throw 0;
      replaceNet(s); requestAnimationFrame(() => canvas.fit()); log(`Imported ${f.name}`);
    } catch { toast('That file is not a Wirebench network'); }
    input.value = '';
  }
  function paletteClick(k: Kind) { const w = canvas.centerWorld(160); addDevice(k, w.x, w.y); }
</script>

<svelte:window onkeydown={onKey} />

<div class="app">
  <header>
    <div class="brand">
      <div class="logo"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2.2" stroke-linecap="round"><circle cx="5" cy="12" r="2.4" /><circle cx="19" cy="5" r="2.4" /><circle cx="19" cy="19" r="2.4" /><path d="M7.2 11l9.6-5M7.2 13l9.6 5" /></svg></div>
      Wirebench <small>prototype</small>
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
    <button class="btn" onclick={example}>Load example</button>
    <button class="btn" onclick={clearAll}>Clear</button>
    <button class="btn" onclick={exportNet}>Export</button>
    <button class="btn" onclick={() => fileIn.click()}>Import</button>
    <input type="file" accept="application/json" hidden bind:this={fileIn} onchange={importNet} />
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
      <Canvas bind:this={canvas} />
      <div class="log">
        <div class="bar">Event log<button class="btn" onclick={() => (app.logs = [])}>Clear</button></div>
        <div id="logList" bind:this={logEl}>
          {#each app.logs as l}<div><span class="t">{l.t}</span><span class={l.cls}>{l.msg}</span></div>{/each}
        </div>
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
        <button class="btn primary" style="width:100%" disabled={app.busy} onclick={sendPing}>Send ping</button>
      </div>
      <Inspector />
    </aside>
  </div>
</div>
<Terminal />
{#if lab.picker}<LabPicker />{/if}
<div class="toast" class:show={!!app.toast}>{app.toast}</div>
