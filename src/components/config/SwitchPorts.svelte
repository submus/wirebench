<script lang="ts">
  // Switch ports: access ports belong to one VLAN; trunk ports carry several, tagged.
  import type { Device, Iface } from '../../lib/types';
  import { save, linkAt, otherEnd, dev, log } from '../../lib/store.svelte';
  import { TYPES } from '../../lib/devices';

  let { d }: { d: Device } = $props();
  const peer = (p: string) => { const l = linkAt(d.id, p); return l ? dev(otherEnd(l, d.id, p).dev) : undefined; };
  const vlanOk = (n: number) => Number.isInteger(n) && n >= 1 && n <= 4094;

  function setVlan(f: Iface, key: 'vlan' | 'native', v: string) {
    const n = Number(v);
    if (vlanOk(n)) { f[key] = n; save(); }
  }
  function setAllowed(f: Iface, v: string) {
    const list = v.split(/[\s,]+/).filter(Boolean).flatMap((x) => {
      const [a, b] = x.split('-').map(Number);
      if (b === undefined) return [a];
      return vlanOk(a) && vlanOk(b) && b >= a && b - a < 512 ? Array.from({ length: b - a + 1 }, (_, i) => a + i) : [];
    }).filter(vlanOk);
    f.allowed = [...new Set(list)].sort((a, b) => a - b);
    save();
  }
  const allowedText = (f: Iface) => (f.allowed ?? []).join(',');
  function setMode(p: string, f: Iface, m: 'access' | 'trunk') {
    f.mode = m; save();
    log(`${d.name}: ${TYPES.switch.portLabel(p)} is now ${m === 'trunk' ? 'a trunk' : `in VLAN ${f.vlan ?? 1}`}`);
  }
  const vlans = $derived([...new Set(TYPES.switch.ports.filter((p) => (d.ifaces[p].mode ?? 'access') === 'access').map((p) => d.ifaces[p].vlan ?? 1))].sort((a, b) => a - b));
</script>

<div class="small muted" style="margin-bottom:8px">Ports in the same VLAN form one network. Use a <b>trunk</b> to carry several VLANs to another switch or a router.</div>
<div class="vl">{#each vlans as v}<span class="pill">VLAN {v}</span>{/each}</div>
<div class="ports">
  {#each TYPES.switch.ports as p}
    {@const f = d.ifaces[p]}
    {@const o = peer(p)}
    <div class="port" class:off={f.shutdown}>
      <span class="n mono">{p.slice(1)}</span>
      <span class="to" title={o ? o.name : 'free'}><span class="dot" style="background:{o ? 'var(--ok)' : 'var(--faint)'}"></span>{o ? o.name : 'free'}</span>
      <select value={f.mode ?? 'access'} onchange={(e) => setMode(p, f, (e.target as HTMLSelectElement).value as 'access' | 'trunk')} aria-label="Port {p.slice(1)} mode">
        <option value="access">access</option><option value="trunk">trunk</option>
      </select>
      {#if (f.mode ?? 'access') === 'access'}
        <input class="mono v" type="number" min="1" max="4094" value={f.vlan ?? 1} onchange={(e) => setVlan(f, 'vlan', (e.target as HTMLInputElement).value)} aria-label="Port {p.slice(1)} VLAN" title="VLAN" />
      {:else}
        <span></span>
        <div class="trunk">
          <label>allowed <input class="mono" type="text" value={allowedText(f)} placeholder="all" onchange={(e) => setAllowed(f, (e.target as HTMLInputElement).value)} aria-label="Port {p.slice(1)} allowed VLANs" /></label>
          <label>native <input class="mono v" type="number" min="1" max="4094" value={f.native ?? 1} onchange={(e) => setVlan(f, 'native', (e.target as HTMLInputElement).value)} aria-label="Port {p.slice(1)} native VLAN" /></label>
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .vl { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 8px; }
  .ports { display: grid; gap: 4px; }
  .port { display: grid; grid-template-columns: 18px 1fr 74px 58px; gap: 6px; align-items: center; font-size: 12px; }
  .port.off { opacity: .5; }
  .n { color: var(--faint); text-align: right; }
  .to { display: flex; align-items: center; gap: 6px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--muted); }
  .port select, .port input, .trunk input { height: 28px; padding: 0 6px; font-size: 12px; min-width: 0; line-height: 26px; }
  .trunk { grid-column: 2 / -1; display: flex; gap: 8px; padding: 2px 0 6px; }
  .trunk label { display: flex; align-items: center; gap: 4px; color: var(--muted); font-size: 11px; }
  .trunk label:first-child { flex: 1; }
  .trunk label:first-child input { flex: 1; }
  .trunk .v { width: 58px; }
</style>
