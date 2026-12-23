<script lang="ts">
  import { app, dev, removeSelected, save, toast, log, arrange, duplicate, copySelection } from '../lib/store.svelte';
  import { TYPES, isHost } from '../lib/devices';
  import { validIp, netOf } from '../lib/ip';
  import { openTerminal } from '../lib/terminal.svelte';
  import HostAddress from './config/HostAddress.svelte';
  import SwitchPorts from './config/SwitchPorts.svelte';
  import RouterIfaces from './config/RouterIfaces.svelte';
  import DhcpPools from './config/DhcpPools.svelte';
  import DnsRecords from './config/DnsRecords.svelte';

  const d = $derived(app.sel?.kind === 'dev' ? dev(app.sel.id) : undefined);
  const link = $derived(app.sel?.kind === 'link' ? app.net.links.find((l) => l.id === app.sel!.id) : undefined);

  let rNet = $state(''), rVia = $state('');
  function addRoute() {
    if (!d) return;
    const [net, pf] = rNet.trim().split('/');
    const p = Number(pf);
    if (!validIp(net) || !/^\d{1,2}$/.test(pf ?? '') || p > 32) return toast('Network must look like 10.0.2.0/24');
    if (!validIp(rVia)) return toast('Next hop must be an IP address');
    d.routes.push({ net: netOf(net, p).split('/')[0], prefix: p, via: rVia.trim() });
    log(`${d.name}: route ${net}/${p} via ${rVia.trim()}`);
    rNet = ''; rVia = ''; save();
  }
</script>

{#if app.multi.length > 1}
  {@const ds = app.multi.map(dev).filter((x) => !!x)}
  {@const ids = new Set(app.multi)}
  {@const inner = app.net.links.filter((l) => ids.has(l.a.dev) && ids.has(l.b.dev)).length}
  <div class="card">
    <h3>{ds.length} devices selected</h3>
    <div class="small muted" style="margin-bottom:10px">
      {#each (['pc', 'server', 'switch', 'router'] as const) as k}{@const n = ds.filter((x) => x!.type === k).length}{#if n}<span class="pill" style="margin:0 6px 6px 0"><span class="dot" style="background:{TYPES[k].color}"></span>{n} {TYPES[k].label}{n > 1 ? (k === 'switch' ? 'es' : 's') : ''}</span>{/if}{/each}
      <div>{inner} cable{inner === 1 ? '' : 's'} between them</div>
    </div>
    <h3>Arrange</h3>
    <div class="arrange">
      <button class="btn" onclick={() => arrange('row')}>Line up in a row</button>
      <button class="btn" onclick={() => arrange('column')}>Line up in a column</button>
      <button class="btn" onclick={() => arrange('spread-x')} disabled={ds.length < 3}>Space evenly ↔</button>
      <button class="btn" onclick={() => arrange('spread-y')} disabled={ds.length < 3}>Space evenly ↕</button>
    </div>
  </div>
  <div class="card" style="display:flex;gap:8px;flex-wrap:wrap">
    <button class="btn" onclick={() => copySelection()}>Copy</button>
    <button class="btn" onclick={duplicate}>Duplicate</button>
    <button class="btn danger" onclick={removeSelected}>Remove {ds.length} devices</button>
  </div>
{:else if d}
  {@const T = TYPES[d.type]}
  <div class="card">
    <h3><span class="dot" style="background:{T.color}"></span>{T.label}
      <button class="btn sm term-btn" title="Open this device's terminal (T)" onclick={() => openTerminal(d.id)}>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 17l6-5-6-5M12 19h8" /></svg>Terminal</button></h3>
    <div class="field"><label for="fName">Name</label><input id="fName" type="text" bind:value={d.name} oninput={save} /></div>
    {#if isHost(d.type)}
      <HostAddress {d} />
    {:else if d.type === 'switch'}
      <SwitchPorts {d} />
    {/if}
  </div>

  {#if d.type === 'router'}
    <RouterIfaces {d} />
    <div class="card routes">
      <h3>Static routes</h3>
      <table><tbody>
        {#each d.routes as r, i}
          <tr><td class="mono">{r.net}/{r.prefix}</td><td class="mono muted">via {r.via}</td>
            <td><button class="linkbtn" aria-label="Remove route" onclick={() => { d.routes.splice(i, 1); save(); }}>✕</button></td></tr>
        {:else}
          <tr><td class="muted small">Only needed to reach networks behind another router. Use 0.0.0.0/0 for a default route.</td></tr>
        {/each}
      </tbody></table>
      <div class="row" style="margin-top:10px">
        <div class="field" style="margin:0"><input type="text" class="mono" bind:value={rNet} placeholder="10.0.2.0/24" aria-label="Network" /></div>
        <div class="field" style="margin:0"><input type="text" class="mono" bind:value={rVia} placeholder="next hop" aria-label="Next hop" /></div>
        <button class="btn" onclick={addRoute}>Add</button>
      </div>
    </div>
  {/if}
  {#if d.type === 'router' || d.type === 'server'}<DhcpPools {d} />{/if}
  {#if d.type === 'server'}<DnsRecords {d} />{/if}
  <div class="card"><button class="btn" onclick={removeSelected}>Remove {T.label.toLowerCase()}</button></div>
{:else if link}
  {@const a = dev(link.a.dev)!}
  {@const b = dev(link.b.dev)!}
  <div class="card">
    <h3>Cable</h3>
    <div class="small">{a.name} <span class="mono muted">{TYPES[a.type].portLabel(link.a.port)}</span> ↔ {b.name} <span class="mono muted">{TYPES[b.type].portLabel(link.b.port)}</span></div>
    <div style="margin-top:12px"><button class="btn" onclick={removeSelected}>Remove cable</button></div>
  </div>
{:else}
  {@const nd = app.net.devices.length}
  {@const nl = app.net.links.length}
  <div class="card"><h3>Network</h3>
    <div class="small muted">{nd} device{nd !== 1 ? 's' : ''}, {nl} cable{nl !== 1 ? 's' : ''}. Select a device to set its addresses.</div></div>
  <div class="card"><h3>Quick guide</h3>
    <ol class="small muted" style="margin:0;padding-left:18px">
      <li>Drag devices onto the canvas.</li><li>Press <b>C</b> and click two devices to cable them.</li>
      <li>Give each PC an IP, mask and gateway, or switch it to DHCP.</li><li>Give the router one IP per connected network.</li><li>Send a ping and watch the packets.</li>
      <li>Select a device and press <b>T</b> for its terminal: try <span class="mono">help</span>. Routers and switches can be set up there too, with <span class="mono">configure terminal</span>.</li>
    </ol></div>
{/if}

<style>
  .term-btn { margin-left: auto; display: inline-flex; gap: 5px; align-items: center; text-transform: none; letter-spacing: 0; color: var(--text); font-weight: 500; }
</style>
