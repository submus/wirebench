<script lang="ts">
  import { app, dev, connect, addDevice, ipLabel, save, loadExample, isSelected, selectedIds, selectDevices, selectLink, selectNone, toggleSelected, setMinimap } from '../lib/store.svelte';
  import { ICONS, TYPES, NW, NH } from '../lib/devices';
  import type { Kind } from '../lib/types';
  import SimBar from './SimBar.svelte';
  import { sim, current } from '../lib/sim.svelte';
  import Minimap from './Minimap.svelte';

  let { onfile }: { onfile?: (f: File) => void } = $props();

  let svg: SVGSVGElement;
  let size = $state({ w: 0, h: 0 });
  let ghost = $state<{ x: number; y: number } | null>(null);
  let panning = $state(false);
  let spaceDown = $state(false);
  let box = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  type Drag =
    | { type: 'nodes'; sx: number; sy: number; start: { id: string; x: number; y: number }[]; moved: boolean }
    | { type: 'pan'; sx: number; sy: number; vx: number; vy: number }
    | { type: 'box'; base: string[] };
  let drag: Drag | null = null;

  const MIN_Z = 0.2, MAX_Z = 3;

  $effect(() => {
    const ro = new ResizeObserver(([e]) => (size = { w: e.contentRect.width, h: e.contentRect.height }));
    ro.observe(svg); return () => ro.disconnect();
  });

  const toWorld = (cx: number, cy: number) => {
    const r = svg.getBoundingClientRect();
    return { x: (cx - r.left - app.view.x) / app.view.z, y: (cy - r.top - app.view.y) / app.view.z };
  };

  export function centerWorld(jitter = 0) {
    const r = svg.getBoundingClientRect();
    return toWorld(r.left + r.width / 2 + (Math.random() - 0.5) * jitter, r.top + r.height / 2 + (Math.random() - 0.5) * jitter * 0.75);
  }

  export function fit() {
    const r = svg.getBoundingClientRect();
    const ds = app.net.devices;
    if (!ds.length) { app.view = { x: r.width / 2, y: r.height / 2, z: 1 }; return; }
    const xs = ds.map((d) => d.x), ys = ds.map((d) => d.y);
    const minX = Math.min(...xs) - NW, maxX = Math.max(...xs) + NW, minY = Math.min(...ys) - NH * 1.5, maxY = Math.max(...ys) + NH * 1.5;
    const z = Math.max(MIN_Z, Math.min(1.4, Math.min(r.width / (maxX - minX), r.height / (maxY - minY))));
    app.view = { z, x: r.width / 2 - ((minX + maxX) / 2) * z, y: r.height / 2 - ((minY + maxY) / 2) * z };
  }

  export function zoomBy(f: number, sx?: number, sy?: number) {
    const r = svg.getBoundingClientRect();
    sx ??= r.width / 2; sy ??= r.height / 2;
    const v = app.view, z = Math.min(MAX_Z, Math.max(MIN_Z, v.z * f));
    app.view = { x: sx - (sx - v.x) * (z / v.z), y: sy - (sy - v.y) * (z / v.z), z };
  }
  export function zoomTo(z: number) { zoomBy(z / app.view.z); }
  /** Pan so the selection is in view (after paste, select all, etc). */
  export function reveal(ids: string[]) {
    const ds = ids.map(dev).filter((d) => !!d);
    if (!ds.length) return;
    const r = svg.getBoundingClientRect(), v = app.view;
    const out = ds.some((d) => { const x = d!.x * v.z + v.x, y = d!.y * v.z + v.y; return x < 40 || y < 40 || x > r.width - 40 || y > r.height - 40; });
    if (!out) return;
    const cx = ds.reduce((s, d) => s + d!.x, 0) / ds.length, cy = ds.reduce((s, d) => s + d!.y, 0) / ds.length;
    app.view = { ...v, x: r.width / 2 - cx * v.z, y: r.height / 2 - cy * v.z };
  }

  function startPan(e: PointerEvent) {
    drag = { type: 'pan', sx: e.clientX, sy: e.clientY, vx: app.view.x, vy: app.view.y };
    panning = true; svg.setPointerCapture(e.pointerId);
  }

  function onDown(e: PointerEvent) {
    // Middle or right button, or Space held: pan from anywhere.
    if (e.button === 1 || e.button === 2 || spaceDown) { e.preventDefault(); return startPan(e); }
    if (e.button !== 0) return;
    const t = e.target as Element;
    const nodeEl = t.closest('.node') as SVGGElement | null, linkEl = t.closest('.link') as SVGGElement | null;
    const w = toWorld(e.clientX, e.clientY);
    const additive = e.shiftKey || e.ctrlKey || e.metaKey;
    if (nodeEl) {
      const id = nodeEl.dataset.id!;
      if (app.mode === 'connect') {
        if (!app.pick) app.pick = id; else { connect(app.pick, id); app.pick = null; ghost = null; }
        return;
      }
      if (additive) { toggleSelected(id); if (!isSelected(id)) return; }
      else if (!isSelected(id)) selectDevices([id]);
      const start = selectedIds().map((i) => dev(i)).filter((d) => !!d).map((d) => ({ id: d!.id, x: d!.x, y: d!.y }));
      drag = { type: 'nodes', sx: w.x, sy: w.y, start, moved: false };
      svg.setPointerCapture(e.pointerId); return;
    }
    if (linkEl && app.mode === 'select') { selectLink(linkEl.dataset.id!); return; }
    if (app.pick) { app.pick = null; ghost = null; return; }
    // Empty space: drag a selection box. Shift/Ctrl adds to the current selection.
    const base = additive ? selectedIds() : [];
    if (!additive) selectNone();
    drag = { type: 'box', base };
    box = { x0: w.x, y0: w.y, x1: w.x, y1: w.y };
    svg.setPointerCapture(e.pointerId);
  }
  function onMove(e: PointerEvent) {
    if (app.mode === 'connect' && app.pick) ghost = toWorld(e.clientX, e.clientY);
    if (!drag) return;
    if (drag.type === 'nodes') {
      const w = toWorld(e.clientX, e.clientY);
      const dx = Math.round((w.x - drag.sx) / 4) * 4, dy = Math.round((w.y - drag.sy) / 4) * 4;
      if (!drag.moved && !dx && !dy) return;
      for (const s of drag.start) { const d = dev(s.id); if (d) { d.x = s.x + dx; d.y = s.y + dy; } }
      drag.moved = true;
    } else if (drag.type === 'pan') {
      app.view.x = drag.vx + e.clientX - drag.sx; app.view.y = drag.vy + e.clientY - drag.sy;
    } else if (box) {
      const w = toWorld(e.clientX, e.clientY);
      box.x1 = w.x; box.y1 = w.y;
      const x0 = Math.min(box.x0, box.x1), x1 = Math.max(box.x0, box.x1), y0 = Math.min(box.y0, box.y1), y1 = Math.max(box.y0, box.y1);
      const hit = app.net.devices.filter((d) => d.x + NW / 2 > x0 && d.x - NW / 2 < x1 && d.y + NH / 2 > y0 && d.y - NH / 2 < y1).map((d) => d.id);
      selectDevices([...drag.base, ...hit]);
    }
  }
  function onUp() {
    if (drag?.type === 'nodes' && drag.moved) save();
    drag = null; panning = false; box = null;
  }
  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const r = svg.getBoundingClientRect();
    // Pinch on a trackpad arrives as ctrl+wheel with small deltas; a mouse wheel as big steps.
    const f = Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015));
    zoomBy(Math.min(1.25, Math.max(0.8, f)), e.clientX - r.left, e.clientY - r.top);
  }
  function onDrop(e: DragEvent) {
    e.preventDefault();
    const file = e.dataTransfer?.files?.[0];
    if (file) return onfile?.(file);
    const type = e.dataTransfer?.getData('text/wb-type') as Kind;
    if (!TYPES[type]) return;
    const w = toWorld(e.clientX, e.clientY);
    addDevice(type, w.x, w.y);
  }
  const typing = (e: KeyboardEvent) => (e.target as HTMLElement).matches('input,select,textarea,button');
  function keyDown(e: KeyboardEvent) { if (e.code === 'Space' && !typing(e)) { spaceDown = true; e.preventDefault(); } }
  function keyUp(e: KeyboardEvent) { if (e.code === 'Space') spaceDown = false; }

  // Precompute cable geometry so the template stays readable.
  const wires = $derived(app.net.links.map((l) => {
    const a = dev(l.a.dev)!, b = dev(l.b.dev)!;
    const dx = b.x - a.x, dy = b.y - a.y, len = Math.hypot(dx, dy) || 1, ux = dx / len, uy = dy / len;
    const edge = Math.min(Math.abs(ux) > 1e-6 ? NW / 2 / Math.abs(ux) : 1e9, Math.abs(uy) > 1e-6 ? NH / 2 / Math.abs(uy) : 1e9);
    const off = Math.min(len / 2 - 4, edge + 7);
    const nx = -uy * 10, ny = ux * 10;
    const ax = a.x + ux * off, ay = a.y + uy * off, bx = b.x - ux * off, by = b.y - uy * off;
    return {
      l, a, b, ax, ay, bx, by, showLabels: len > 2 * edge + 90,
      la: { x: ax + ux * 24 + nx, y: ay + uy * 24 + ny + 3, t: TYPES[a.type].portLabel(l.a.port) },
      lb: { x: bx - ux * 24 + nx, y: by - uy * 24 + ny + 3, t: TYPES[b.type].portLabel(l.b.port) },
    };
  }));
  const pickDev = $derived(app.pick ? dev(app.pick) : null);

  // Step-through: where the packet is, which cable it is on, and the cables it already crossed.
  const simHop = $derived(sim.open ? current() : undefined);
  const trail = $derived(new Set(sim.open ? sim.steps.slice(0, sim.cursor).filter((h) => h.link && h.phase === simHop?.phase).map((h) => h.link!) : []));
  const simPkt = $derived.by(() => {
    const h = simHop; if (!h) return null;
    const a = dev(h.at); if (!a) return null;
    const b = h.to ? dev(h.to) : undefined;
    const t = b ? sim.t : 0, e = t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
    // Sit on the device's top edge while waiting there, so the name stays readable.
    const lift = b ? (1 - Math.min(1, Math.min(t, 1 - t) * 8)) * (NH / 2 + 4) : NH / 2 + 4;
    const x = b ? a.x + (b.x - a.x) * e : a.x, y = (b ? a.y + (b.y - a.y) * e : a.y) - lift;
    const color = h.action === 'drop' ? 'var(--bad)' : h.phase === 'request' ? 'var(--pkt)' : 'var(--ok)';
    const tag = h.action === 'drop' ? 'dropped' : `${h.phase === 'request' ? 'request' : 'reply'} · ttl ${h.ttl}`;
    return { x, y, color, tag, drop: h.action === 'drop' };
  });
  const v = $derived(app.view);
  const boxRect = $derived(box ? { x: Math.min(box.x0, box.x1), y: Math.min(box.y0, box.y1), w: Math.abs(box.x1 - box.x0), h: Math.abs(box.y1 - box.y0) } : null);
  const nSel = $derived(app.multi.length);
</script>

<svelte:window onkeydown={keyDown} onkeyup={keyUp} onblur={() => (spaceDown = false)} />

<div class="stage" class:connect={app.mode === 'connect'} class:panning class:grab={spaceDown && !panning} role="application" ondragover={(e) => e.preventDefault()} ondrop={onDrop}>
  <svg id="canvas" role="presentation" bind:this={svg} onpointerdown={onDown} onpointermove={onMove} onpointerup={onUp} onpointercancel={onUp} onwheel={onWheel} oncontextmenu={(e) => e.preventDefault()}>
    <defs>
      <pattern id="dots" width="24" height="24" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="1" fill="var(--grid)" /></pattern>
    </defs>
    <rect x="-5000" y="-5000" width="10000" height="10000" fill="url(#dots)"
      transform="translate({v.x % (24 * v.z)},{v.y % (24 * v.z)}) scale({v.z})" />
    <g transform="translate({v.x},{v.y}) scale({v.z})">
      {#each wires as w (w.l.id)}
        <g class="link {simHop?.link === w.l.id ? 'simlink ' + simHop.phase : trail.has(w.l.id) ? 'trail ' + simHop?.phase : ''}" class:sel={app.sel?.kind === 'link' && app.sel.id === w.l.id} data-id={w.l.id}>
          <line class="wire" x1={w.a.x} y1={w.a.y} x2={w.b.x} y2={w.b.y} />
          <line class="hit" x1={w.a.x} y1={w.a.y} x2={w.b.x} y2={w.b.y} />
          <circle class="led" cx={w.ax} cy={w.ay} r="3" /><circle class="led" cx={w.bx} cy={w.by} r="3" />
          {#if w.showLabels}
            <text class="port" x={w.la.x} y={w.la.y} text-anchor="middle">{w.la.t}</text>
            <text class="port" x={w.lb.x} y={w.lb.y} text-anchor="middle">{w.lb.t}</text>
          {/if}
        </g>
      {/each}
      {#if pickDev && ghost}
        <line class="ghost" x1={pickDev.x} y1={pickDev.y} x2={ghost.x} y2={ghost.y} />
      {/if}
      {#each app.net.devices as d (d.id)}
        <g class="node {app.flash[d.id] ?? ''} {simHop?.at === d.id ? 'simcur ' + simHop.action : ''}" class:sel={isSelected(d.id)} class:pick={app.pick === d.id}
          data-id={d.id} transform="translate({d.x},{d.y})">
          <rect class="body" x={-NW / 2} y={-NH / 2} width={NW} height={NH} rx="14" />
          <rect x={-NW / 2 + 10} y="-17" width="34" height="34" rx="9" fill={TYPES[d.type].color} opacity=".14" />
          <svg x={-NW / 2 + 14} y="-13" width="26" height="26" viewBox="0 0 32 32" style="color:{TYPES[d.type].color}">{@html ICONS[d.type]}</svg>
          <text class="name" x={-NW / 2 + 52} y="-2">{d.name}</text>
          <text class="ip" x={-NW / 2 + 52} y="13">{ipLabel(d)}</text>
        </g>
      {/each}
      {#if boxRect}
        <rect class="marquee" x={boxRect.x} y={boxRect.y} width={boxRect.w} height={boxRect.h} rx="4" />
      {/if}
      {#each app.packets as p (p.id)}
        <g class="pkt" style="color:{p.color}" transform="translate({p.x},{p.y})">
          <rect x="-9" y="-6" width="18" height="12" rx="3" fill={p.color} />
          <path d="M-5 -2.5 L0 1.5 L5 -2.5" stroke="#10141A" stroke-width="1.4" fill="none" opacity=".9" />
        </g>
      {/each}
      {#if simPkt}
        <g class="pkt simpkt" style="color:{simPkt.color}" transform="translate({simPkt.x},{simPkt.y})">
          <rect x="-11" y="-7.5" width="22" height="15" rx="3.5" fill={simPkt.color} />
          {#if simPkt.drop}<path d="M-4 -3.5 L4 3.5 M4 -3.5 L-4 3.5" stroke="#10141A" stroke-width="1.8" stroke-linecap="round" />
          {:else}<path d="M-6 -3 L0 1.8 L6 -3" stroke="#10141A" stroke-width="1.6" fill="none" />{/if}
          <g class="pkttag" transform="translate(0,-19)">
            <rect x={-(simPkt.tag.length * 3.4 + 9)} y="-9" width={simPkt.tag.length * 6.8 + 18} height="17" rx="8.5" />
            <text text-anchor="middle" y="3.5">{simPkt.tag}</text>
          </g>
        </g>
      {/if}
    </g>
  </svg>

  <SimBar />

  {#if app.mode === 'connect'}
    <div class="hint">{#if pickDev}Cable from <b>{pickDev.name}</b>: click the device to connect to. <b>Esc</b> cancels.{:else}<b>Cable mode:</b> click a device, then another. Ports are picked automatically.{/if}</div>
  {:else if app.net.devices.length}
    <div class="hint">{#if nSel}<b>{nSel} selected</b> · drag to move · <b>Ctrl+D</b> duplicate · <b>Del</b> remove{:else}Drag empty space to select · <b>Space</b>+drag or right-drag to pan · scroll to zoom · <b>?</b> shortcuts{/if}</div>
  {/if}

  {#if !app.net.devices.length}
    <div class="empty"><div>
      <h2>Build your first network</h2>Drag a PC, switch or router from the left.<br />Or start from a ready-made two-subnet setup.<br />
      <button class="btn primary" onclick={() => { loadExample(); requestAnimationFrame(fit); }}>Load example network</button>
    </div></div>
  {/if}

  {#if app.minimap && app.net.devices.length && size.w}
    <Minimap width={size.w} height={size.h} />
  {/if}

  <div class="zoom">
    <button class="btn icon" onclick={() => zoomBy(1 / 1.2)} aria-label="Zoom out" title="Zoom out (Ctrl −)">−</button>
    <button class="btn zoomlvl mono" onclick={() => zoomTo(1)} title="Reset to 100%">{Math.round(v.z * 100)}%</button>
    <button class="btn icon" onclick={() => zoomBy(1.2)} aria-label="Zoom in" title="Zoom in (Ctrl +)">+</button>
    <button class="btn icon" onclick={fit} title="Fit everything (F)" aria-label="Fit">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" /></svg></button>
    <button class="btn icon" class:on={app.minimap} onclick={() => setMinimap(!app.minimap)} title="Overview map (M)" aria-label="Toggle overview map">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2z" /><path d="M9 4v14M15 6v14" /></svg></button>
  </div>
</div>
