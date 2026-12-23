<script lang="ts">
  // DHCP pools served by a router or a server.
  import type { Device } from '../../lib/types';
  import { save, toast, log } from '../../lib/store.svelte';
  import { validIp, netOf } from '../../lib/ip';

  let { d }: { d: Device } = $props();
  let adding = $state(false);
  let f = $state({ name: '', net: '', gateway: '', dns: '', start: '', end: '' });
  const opt = (v: string) => v.trim() === '' || validIp(v);

  function add() {
    const [net, pf] = f.net.trim().split('/');
    const p = Number(pf);
    if (!validIp(net) || !/^\d{1,2}$/.test(pf ?? '') || p < 8 || p > 30) return toast('Network must look like 192.168.10.0/24');
    if (![f.gateway, f.dns, f.start, f.end].every(opt)) return toast('Gateway, DNS and range must be IP addresses');
    const name = f.name.trim() || `pool${d.pools.length + 1}`;
    d.pools.push({ name, net: netOf(net, p).split('/')[0], prefix: p, start: f.start.trim(), end: f.end.trim(), gateway: f.gateway.trim(), dns: f.dns.trim() });
    log(`${d.name}: DHCP pool ${name} for ${netOf(net, p)}`);
    f = { name: '', net: '', gateway: '', dns: '', start: '', end: '' };
    adding = false; save();
  }
</script>

<div class="card routes">
  <h3>DHCP pools</h3>
  {#each d.pools as p, i}
    <div class="pool">
      <div class="head"><b>{p.name}</b><span class="mono muted">{p.net ? `${p.net}/${p.prefix}` : 'no network yet'}</span>
        <button class="linkbtn" aria-label="Remove pool" onclick={() => { d.pools.splice(i, 1); save(); }}>✕</button></div>
      <div class="small muted mono">
        {p.start || p.end ? `${p.start || 'first'} – ${p.end || 'last'}` : 'whole subnet'} · gw {p.gateway || '-'} · dns {p.dns || '-'}
      </div>
    </div>
  {:else}
    <div class="muted small">Hand out addresses to hosts set to DHCP. {d.type === 'router' ? 'A pool serves the interface in the same subnet, or relayed requests from that subnet.' : 'Hosts on other networks reach this server through a router with a helper address.'}</div>
  {/each}
  {#if adding}
    <div class="form">
      <div class="row"><div class="field"><input class="mono" bind:value={f.name} placeholder="name, e.g. office" aria-label="Pool name" /></div>
        <div class="field"><input class="mono" bind:value={f.net} placeholder="192.168.10.0/24" aria-label="Pool network" /></div></div>
      <div class="row"><div class="field"><input class="mono" bind:value={f.gateway} placeholder="gateway" aria-label="Gateway" /></div>
        <div class="field"><input class="mono" bind:value={f.dns} placeholder="DNS server" aria-label="DNS server" /></div></div>
      <div class="row"><div class="field"><input class="mono" bind:value={f.start} placeholder="first (optional)" aria-label="First address" /></div>
        <div class="field"><input class="mono" bind:value={f.end} placeholder="last (optional)" aria-label="Last address" /></div></div>
      <div class="row"><button class="btn primary" onclick={add}>Add pool</button><button class="btn" onclick={() => (adding = false)}>Cancel</button></div>
    </div>
  {:else}
    <button class="btn sm" style="margin-top:10px" onclick={() => (adding = true)}>+ New pool</button>
  {/if}
</div>

<style>
  .pool { border: 1px solid var(--border); border-radius: 10px; padding: 8px 10px; margin-bottom: 6px; background: var(--panel-2); }
  .pool .head { display: flex; gap: 8px; align-items: center; margin-bottom: 2px; }
  .pool .head .linkbtn { margin-left: auto; }
  .form { margin-top: 10px; }
  .form .field { margin-bottom: 6px; }
</style>
