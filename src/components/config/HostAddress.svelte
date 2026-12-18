<script lang="ts">
  // A PC's or server's addressing: static, or from DHCP. Plus the DNS server it asks.
  import type { Device } from '../../lib/types';
  import { save, linkAt } from '../../lib/store.svelte';
  import { validIp } from '../../lib/ip';
  import { exec, term } from '../../lib/terminal.svelte';
  import PrefixSelect from './PrefixSelect.svelte';

  let { d }: { d: Device } = $props();
  const bad = (v: string) => v.trim() !== '' && !validIp(v);
  const f = $derived(d.ifaces.eth0);

  function setDhcp(on: boolean) {
    if (on === d.dhcp) return;
    d.dhcp = on;
    if (on) { f.ip = ''; d.gw = ''; d.dns = ''; save(); exec(d.id, 'ipconfig /renew', true); }
    else save();
  }
</script>

<div class="seg full" role="radiogroup" aria-label="Address source">
  <button class:on={!d.dhcp} role="radio" aria-checked={!d.dhcp} onclick={() => setDhcp(false)}>Static</button>
  <button class:on={d.dhcp} role="radio" aria-checked={d.dhcp} onclick={() => setDhcp(true)}>DHCP</button>
</div>
{#if d.dhcp}
  <div class="lease">
    {#if validIp(f.ip)}
      <div><span>Address</span><b class="mono">{f.ip}/{f.prefix}</b></div>
      <div><span>Gateway</span><b class="mono">{d.gw || '-'}</b></div>
      <div><span>DNS</span><b class="mono">{d.dns || '-'}</b></div>
    {:else}
      <div class="muted small">No lease yet. A router or server on this network needs a DHCP pool, or the router needs a helper address.</div>
    {/if}
    <button class="btn sm" disabled={term.busy} onclick={() => exec(d.id, 'ipconfig /renew', true)}>Renew lease</button>
  </div>
{:else}
  <div class="row">
    <div class="field"><label for="fIp">IP address</label>
      <input id="fIp" type="text" class="mono" class:invalid={bad(f.ip)} bind:value={f.ip} oninput={save} placeholder="192.168.1.10" /></div>
    <div class="field" style="flex:.8"><label for="fPf">Mask</label><PrefixSelect iface={f} /></div>
  </div>
  <div class="field"><label for="fGw">Default gateway</label>
    <input id="fGw" type="text" class="mono" class:invalid={bad(d.gw)} bind:value={d.gw} oninput={save} placeholder="192.168.1.1" /></div>
  <div class="field"><label for="fDns">DNS server</label>
    <input id="fDns" type="text" class="mono" class:invalid={bad(d.dns)} bind:value={d.dns} oninput={save} placeholder="optional, e.g. 10.0.0.53" /></div>
{/if}
<div class="small muted">Port: <span class="mono">eth0</span> · {#if linkAt(d.id, 'eth0')}<span style="color:var(--ok)">connected</span>{:else}not connected{/if}</div>

<style>
  .seg.full { display: flex; margin-bottom: 10px; }
  .seg.full button { flex: 1; }
  .lease { border: 1px solid var(--border); border-radius: 10px; padding: 10px; background: var(--panel-2); margin-bottom: 10px; display: grid; gap: 4px; }
  .lease div { display: flex; justify-content: space-between; font-size: 12px; }
  .lease span { color: var(--muted); }
  .lease .btn { justify-self: start; margin-top: 6px; }
</style>
