<script lang="ts">
  // Overview of the whole topology. The bright frame is what the canvas shows;
  // click or drag anywhere on the map to move the view there.
  import { app, dev, isSelected } from '../lib/store.svelte';
  import { TYPES, NW, NH } from '../lib/devices';

  let { width, height }: { width: number; height: number } = $props();

  const MW = 200, MH = 130, PAD = 120;
  type Box = { x: number; y: number; w: number; h: number };

  const vp = $derived<Box>({ x: -app.view.x / app.view.z, y: -app.view.y / app.view.z, w: width / app.view.z, h: height / app.view.z });

  function bounds(): Box {
    const ds = app.net.devices;
    let x0 = vp.x, y0 = vp.y, x1 = vp.x + vp.w, y1 = vp.y + vp.h;
    for (const d of ds) {
      x0 = Math.min(x0, d.x - NW / 2 - PAD); x1 = Math.max(x1, d.x + NW / 2 + PAD);
      y0 = Math.min(y0, d.y - NH / 2 - PAD); y1 = Math.max(y1, d.y + NH / 2 + PAD);
    }
    return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
  }
  // Frozen while dragging, so the map does not rescale under the pointer.
  let frozen = $state<Box | null>(null);
  const b = $derived(frozen ?? bounds());
  const s = $derived(Math.min(MW / b.w, MH / b.h));
  const ox = $derived((MW - b.w * s) / 2), oy = $derived((MH - b.h * s) / 2);
  const mx = (x: number) => ox + (x - b.x) * s, my = (y: number) => oy + (y - b.y) * s;

  function centerOn(e: PointerEvent, el: SVGSVGElement) {
    const r = el.getBoundingClientRect();
    const wx = b.x + (e.clientX - r.left - ox) / s, wy = b.y + (e.clientY - r.top - oy) / s;
    app.view.x = width / 2 - wx * app.view.z; app.view.y = height / 2 - wy * app.view.z;
  }
  function down(e: PointerEvent) {
    const el = e.currentTarget as SVGSVGElement;
    frozen = bounds(); el.setPointerCapture(e.pointerId); centerOn(e, el);
    e.stopPropagation();
  }
  function move(e: PointerEvent) { if (frozen) centerOn(e, e.currentTarget as SVGSVGElement); }
  function up() { frozen = null; }
</script>

<div class="minimap" aria-label="Overview map">
  <svg width={MW} height={MH} role="presentation" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
    {#each app.net.links as l (l.id)}
      {@const a = dev(l.a.dev)}{@const c = dev(l.b.dev)}
      {#if a && c}<line x1={mx(a.x)} y1={my(a.y)} x2={mx(c.x)} y2={my(c.y)} class="mm-wire" />{/if}
    {/each}
    {#each app.net.devices as d (d.id)}
      <rect x={mx(d.x - NW / 2)} y={my(d.y - NH / 2)} width={Math.max(3, NW * s)} height={Math.max(2, NH * s)} rx="2"
        fill={TYPES[d.type].color} opacity={isSelected(d.id) ? 1 : 0.55} />
    {/each}
    <rect class="mm-view" x={mx(vp.x)} y={my(vp.y)} width={vp.w * s} height={vp.h * s} rx="3" />
  </svg>
</div>
