<script lang="ts">
  import Canvas from './components/Canvas.svelte';
  import Inspector from './components/Inspector.svelte';
  import { app, addDevice, setMode, removeSelected, clearAll, loadExample, replaceNet, sendPing, setTheme, log, toast } from './lib/store.svelte';
  import { ICONS, TYPES } from './lib/devices';
  import { validIp } from './lib/ip';
  import { engineName, warmUp } from './lib/engine';
  import type { Kind } from './lib/types';
  import { onMount, tick } from 'svelte';

  let canvas: ReturnType<typeof Canvas>;
  let fileIn: HTMLInputElement;
  let logEl: HTMLDivElement;
  const kinds: Kind[] = ['pc', 'switch', 'router'];

  const sources = $derived(app.net.devices.filter((d) => d.type !== 'switch'));
  const knownIps = $derived(app.net.devices.flatMap((d) => Object.values(d.ifaces).filter((f) => validIp(f.ip)).map((f) => ({ ip: f.ip.trim(), name: d.name }))));

  // Keep the ping source valid as devices come and go.
  $effect(() => { if (!sources.some((d) => d.id === app.ping.from)) app.ping.from = sources[0]?.id ?? ''; });
  // Auto-scroll the log.
  $effect(() => { app.logs.length; tick().then(() => logEl && (logEl.scrollTop = logEl.scrollHeight)); });

  onMount(() => { setTheme(app.theme); warmUp(); requestAnimationFrame(() => canvas.fit()); });

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t.matches('input,select,textarea')) { if (e.key === 'Enter' && t.id === 'pingTo') sendPing(); return; }
    if (e.key === 'Delete' || e.key === 'Backspace') { removeSelected(); e.preventDefault(); }
    else if (e.key === 'c' || e.key === 'C') setMode('connect');
    else if (e.key === 'v' || e.key === 'V') setMode('select');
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
    <button class="btn" onclick={example}>Load example</button>
    <button class="btn" onclick={clearAll}>Clear</button>
    <button class="btn" onclick={exportNet}>Export</button>
    <button class="btn" onclick={() => fileIn.click()}>Import</button>
    <input type="file" accept="application/json" hidden bind:this={fileIn} onchange={importNet} />
    <button class="btn icon" title="Toggle light / dark" aria-label="Toggle theme" onclick={() => setTheme(app.theme === 'dark' ? 'light' : 'dark')}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z" /></svg>
    </button>
  </header>

  <div class="main">
    <div class="palette">
      <div class="label">Devices</div>
      {#each kinds as k}
        <div class="tool" draggable="true" role="button" tabindex="0" title="Drag onto canvas, or click"
          ondragstart={(e) => e.dataTransfer?.setData('text/wb-type', k)} onclick={() => paletteClick(k)} onkeydown={(e) => e.key === 'Enter' && paletteClick(k)}>
          <svg viewBox="0 0 32 32" style="color:{TYPES[k].color}">{@html ICONS[k]}</svg>{TYPES[k].label}
        </div>
      {/each}
    </div>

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
            {#each sources as d (d.id)}<option value={d.id}>{d.name}{d.type === 'pc' && validIp(d.ifaces.eth0.ip) ? ` (${d.ifaces.eth0.ip.trim()})` : ''}</option>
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
<div class="toast" class:show={!!app.toast}>{app.toast}</div>
