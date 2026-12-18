<script lang="ts">
  // DNS records a server answers for. A server with at least one record is a DNS server.
  import type { Device } from '../../lib/types';
  import { save, toast, log } from '../../lib/store.svelte';
  import { validIp } from '../../lib/ip';

  let { d }: { d: Device } = $props();
  let name = $state(''), ip = $state('');
  function add() {
    const n = name.trim().toLowerCase().replace(/\.$/, '');
    if (!/^[a-z0-9-]+(\.[a-z0-9-]+)*$/.test(n)) return toast('Name must look like web.lab');
    if (!validIp(ip)) return toast('Address must be an IP address');
    d.records = [...d.records.filter((r) => r.name.toLowerCase() !== n), { name: n, ip: ip.trim() }];
    log(`${d.name}: DNS ${n} → ${ip.trim()}`);
    name = ''; ip = ''; save();
  }
</script>

<div class="card routes">
  <h3>DNS records</h3>
  <table><tbody>
    {#each d.records as r, i}
      <tr><td class="mono">{r.name}</td><td class="mono muted">{r.ip}</td>
        <td><button class="linkbtn" aria-label="Remove record" onclick={() => { d.records.splice(i, 1); save(); }}>✕</button></td></tr>
    {:else}
      <tr><td class="muted small">Add a name to make this server answer DNS queries. Hosts point at it with their DNS server setting.</td></tr>
    {/each}
  </tbody></table>
  <div class="row" style="margin-top:10px">
    <div class="field" style="margin:0"><input type="text" class="mono" bind:value={name} placeholder="web.lab" aria-label="Name" onkeydown={(e) => e.key === 'Enter' && add()} /></div>
    <div class="field" style="margin:0"><input type="text" class="mono" bind:value={ip} placeholder="10.0.0.10" aria-label="Address" onkeydown={(e) => e.key === 'Enter' && add()} /></div>
    <button class="btn" onclick={add}>Add</button>
  </div>
</div>
