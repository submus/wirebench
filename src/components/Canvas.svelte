<script lang="ts">
  import { app, dev, connect, addDevice, ipLabel, save, loadExample } from '../lib/store.svelte';
  import { ICONS, TYPES, NW, NH } from '../lib/devices';
  import type { Kind } from '../lib/types';
  import SimBar from './SimBar.svelte';
  import { sim, current } from '../lib/sim.svelte';

  let svg: SVGSVGElement;
  let ghost = $state<{ x: number; y: number } | null>(null);
  let panning = $state(false);
  let drag: { type: 'node'; id: string; dx: number; dy: number; moved: boolean } | { type: 'pan'; sx: number; sy: number; vx: number; vy: number } | null = null;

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
    const z = Math.min(1.4, Math.min(r.width / (maxX - minX), r.height / (maxY - minY)));
    app.view = { z, x: r.width / 2 - ((minX + maxX) / 2) * z, y: r.height / 2 - ((minY + maxY) / 2) * z };
  }

  export function zoomBy(f: number, sx?: number, sy?: number) {
    const r = svg.getBoundingClientRect();
    sx ??= r.width / 2; sy ??= r.height / 2;
    const v = app.view, z = Math.min(2.5, Math.max(0.35, v.z * f));
    app.view = { x: sx - (sx - v.x) * (z / v.z), y: sy - (sy - v.y) * (z / v.z), z };
  }

  function onDown(e: PointerEvent) {
    const t = e.target as Element;
    const nodeEl = t.closest('.node') as SVGGElement | null, linkEl = t.closest('.link') as SVGGElement | null;
    const w = toWorld(e.clientX, e.clientY);
    if (nodeEl) {
      const id = nodeEl.dataset.id!;
      if (app.mode === 'connect') {
        if (!app.pick) app.pick = id; else { connect(app.pick, id); app.pick = null; ghost = null; }
        return;
      }
      const d = dev(id)!;
      app.sel = { kind: 'dev', id };
      drag = { type: 'node', id, dx: w.x - d.x, dy: w.y - d.y, moved: false };
      svg.setPointerCapture(e.pointerId); return;
    }
    if (linkEl && app.mode === 'select') { app.sel = { kind: 'link', id: linkEl.dataset.id! }; return; }
    if (app.pick) { app.pick = null; ghost = null; }
    app.sel = null;
    drag = { type: 'pan', sx: e.clientX, sy: e.clientY, vx: app.view.x, vy: app.view.y };
    panning = true; svg.setPointerCapture(e.pointerId);
  }
  function onMove(e: PointerEvent) {
    if (app.mode === 'connect' && app.pick) ghost = toWorld(e.clientX, e.clientY);
    if (!drag) return;
    if (drag.type === 'node') {
      const w = toWorld(e.clientX, e.clientY), d = dev(drag.id)!;
      d.x = Math.round((w.x - drag.dx) / 4) * 4; d.y = Math.round((w.y - drag.dy) / 4) * 4; drag.moved = true;
    } else {
      app.view.x = drag.vx + e.clientX - drag.sx; app.view.y = drag.vy + e.clientY - drag.sy;
    }
  }
  function onUp() { if (drag?.type === 'node' && drag.moved) save(); drag = null; panning = false; }
  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const r = svg.getBoundingClientRect();
    zoomBy(e.deltaY < 0 ? 1.1 : 1 / 1.1, e.clientX - r.left, e.clientY - r.top);
  }
  function onDrop(e: DragEvent) {
    e.preventDefault();
    const type = e.dataTransfer?.getData('text/wb-type') as Kind;
    if (!TYPES[type]) return;
    const w = toWorld(e.clientX, e.clientY);
    addDevice(type, w.x, w.y);
  }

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
  const trail = $derived(new Set(sim.open ? sim.hops.slice(0, sim.cursor).filter((h) => h.link && h.phase === simHop?.phase).map((h) => h.link!) : []));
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
</script>

<div class="stage" class:connect={app.mode === 'connect'} class:panning role="application" ondragover={(e) => e.preventDefault()} ondrop={onDrop}>
  <svg id="canvas" role="presentation" bind:this={svg} onpointerdown={onDown} onpointermove={onMove} onpointerup={onUp} onwheel={onWheel}>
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
        <g class="node {app.flash[d.id] ?? ''} {simHop?.at === d.id ? 'simcur ' + simHop.action : ''}" class:sel={app.sel?.kind === 'dev' && app.sel.id === d.id} class:pick={app.pick === d.id}
          data-id={d.id} transform="translate({d.x},{d.y})">
          <rect class="body" x={-NW / 2} y={-NH / 2} width={NW} height={NH} rx="14" />
          <rect x={-NW / 2 + 10} y="-17" width="34" height="34" rx="9" fill={TYPES[d.type].color} opacity=".14" />
          <svg x={-NW / 2 + 14} y="-13" width="26" height="26" viewBox="0 0 32 32" style="color:{TYPES[d.type].color}">{@html ICONS[d.type]}</svg>
          <text class="name" x={-NW / 2 + 52} y="-2">{d.name}</text>
          <text class="ip" x={-NW / 2 + 52} y="13">{ipLabel(d)}</text>
        </g>
      {/each}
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
    <div class="hint">Drag to move · drag empty space to pan · scroll to zoom · <b>Del</b> removes selection</div>
  {/if}

  {#if !app.net.devices.length}
    <div class="empty"><div>
      <h2>Build your first network</h2>Drag a PC, switch or router from the left.<br />Or start from a ready-made two-subnet setup.<br />
      <button class="btn primary" onclick={() => { loadExample(); requestAnimationFrame(fit); }}>Load example network</button>
    </div></div>
  {/if}

  <div class="zoom">
    <button class="btn icon" onclick={() => zoomBy(1 / 1.2)} aria-label="Zoom out">−</button>
    <button class="btn icon" onclick={fit} title="Fit" aria-label="Fit">⤢</button>
    <button class="btn icon" onclick={() => zoomBy(1.2)} aria-label="Zoom in">+</button>
  </div>
</div>
