<script lang="ts">
  // Router interfaces: address, on/off, DHCP relay, and VLAN sub-interfaces (router on a stick).
  import type { Device } from '../../lib/types';
  import { save, linkAt, otherEnd, dev, toast, log } from '../../lib/store.svelte';
  import { TYPES } from '../../lib/devices';
  import { validIp } from '../../lib/ip';
  import PrefixSelect from './PrefixSelect.svelte';

  let { d }: { d: Device } = $props();
  const T = TYPES.router;
  const bad = (v: string | undefined) => !!v && v.trim() !== '' && !validIp(v);
  const peer = (p: string) => { const l = linkAt(d.id, p); return l ? dev(otherEnd(l, d.id, p).dev) : undefined; };
  const subs = (p: string) => Object.keys(d.ifaces).filter((k) => k.startsWith(p + '.')).sort((a, b) => Number(a.split('.')[1]) - Number(b.split('.')[1]));
  let open = $state<Record<string, boolean>>({});
  let newVlan = $state<Record<string, string>>({});

  function addSub(p: string) {
    const v = Number(newVlan[p]);
    if (!Number.isInteger(v) || v < 1 || v > 4094) return toast('VLAN must be a number from 1 to 4094');
    const key = `${p}.${v}`;
    if (d.ifaces[key]) return toast(`${T.portLabel(key)} already exists`);
    d.ifaces[key] = { ip: '', prefix: 24, vlan: v };
    newVlan[p] = ''; save();
    log(`${d.name}: added sub-interface ${T.portLabel(key)} for VLAN ${v}`);
  }
  function removeSub(k: string) { delete d.ifaces[k]; save(); }
</script>

{#snippet ifaceRow(k: string, label: string, note: string, isSub: boolean)}
  {@const f = d.ifaces[k]}
  <div class="iface" class:sub={isSub} class:off={f.shutdown}>
    <div class="head"><b>{label}</b>
      <span class="pill"><span class="dot" style="background:{f.shutdown ? 'var(--bad)' : note.startsWith('to ') || isSub ? 'var(--ok)' : 'var(--faint)'}"></span>{f.shutdown ? 'shut down' : note}</span></div>
    <div class="row">
      <div class="field" style="margin:0"><input type="text" class="mono" class:invalid={bad(f.ip)} bind:value={f.ip} oninput={save} placeholder="IP address" aria-label="{label} IP" /></div>
      <div class="field" style="margin:0;flex:.8"><PrefixSelect iface={f} /></div>
      <button class="btn icon sm more" class:on={open[k]} title="More settings" aria-label="More settings for {label}" onclick={() => (open[k] = !open[k])}>⋯</button>
    </div>
    {#if open[k]}
      <div class="extra">
        <label class="chk"><input type="checkbox" bind:checked={f.shutdown} onchange={save} /> Shut down</label>
        <div class="field" style="margin:0"><label for="h-{k}">DHCP helper (relay to server)</label>
          <input id="h-{k}" type="text" class="mono" class:invalid={bad(f.helper)} value={f.helper ?? ''} oninput={(e) => { f.helper = (e.target as HTMLInputElement).value; save(); }} placeholder="e.g. 10.0.0.53" /></div>
        {#if isSub}<button class="linkbtn danger" onclick={() => removeSub(k)}>Remove sub-interface</button>{/if}
      </div>
    {/if}
  </div>
{/snippet}

<div class="card">
  <h3>Interfaces</h3>
  {#each T.ports as p}
    {@const o = peer(p)}
    {@render ifaceRow(p, T.portLabel(p), o ? 'to ' + o.name : 'unplugged', false)}
    {#each subs(p) as k}
      {@render ifaceRow(k, T.portLabel(k), `VLAN ${d.ifaces[k].vlan ?? '?'}`, true)}
    {/each}
    {#if open[p + '+']}
      <div class="addsub">
        <input class="mono" type="number" min="1" max="4094" placeholder="VLAN" bind:value={newVlan[p]} aria-label="VLAN for new sub-interface" onkeydown={(e) => e.key === 'Enter' && addSub(p)} />
        <button class="btn sm" onclick={() => addSub(p)}>Add {T.portLabel(p)}.{newVlan[p] || 'N'}</button>
        <button class="linkbtn" onclick={() => (open[p + '+'] = false)}>cancel</button>
      </div>
    {:else if o}
      <button class="linkbtn addlink" onclick={() => (open[p + '+'] = true)}>+ VLAN sub-interface on {T.portLabel(p)}</button>
    {/if}
  {/each}
  <div class="small muted">Sub-interfaces let one cable to a trunk port route between VLANs.</div>
</div>

<style>
  .iface.sub { margin-left: 16px; border-style: dashed; }
  .iface.off { opacity: .6; }
  .more { padding: 4px 8px; }
  .extra { display: grid; gap: 8px; margin-top: 8px; }
  .chk { display: flex; gap: 6px; align-items: center; font-size: 12px; color: var(--muted); }
  .addsub { display: flex; gap: 6px; align-items: center; margin: -2px 0 10px 16px; }
  .addsub input { width: 80px; padding: 3px 6px; }
  .addlink { display: block; margin: -2px 0 10px 16px; font-size: 12px; }
  .addlink, .addsub .linkbtn { color: var(--accent); }
  .danger { color: var(--bad); justify-self: start; }
</style>
