<script lang="ts">
  import { app, dev, linkAt, otherEnd, removeSelected, save, toast, log, arrange, duplicate, copySelection } from '../lib/store.svelte';
  import { TYPES } from '../lib/devices';
  import { validIp, netOf, maskStr, PREFIXES } from '../lib/ip';

  const d = $derived(app.sel?.kind === 'dev' ? dev(app.sel.id) : undefined);
  const link = $derived(app.sel?.kind === 'link' ? app.net.links.find((l) => l.id === app.sel!.id) : undefined);
  const bad = (v: string) => v.trim() !== '' && !validIp(v);
  const peer = (id: string, p: string) => { const l = linkAt(id, p); return l ? dev(otherEnd(l, id, p).dev) : undefined; };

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

{#snippet prefixSelect(iface: { prefix: number })}
  <select class="mono prefix" bind:value={iface.prefix} onchange={save}>
    {#each PREFIXES as p}<option value={p} title={maskStr(p)}>/{p}</option>{/each}
  </select>
{/snippet}

{#if app.multi.length > 1}
  {@const ds = app.multi.map(dev).filter((x) => !!x)}
  {@const ids = new Set(app.multi)}
  {@const inner = app.net.links.filter((l) => ids.has(l.a.dev) && ids.has(l.b.dev)).length}
  <div class="card">
    <h3>{ds.length} devices selected</h3>
    <div class="small muted" style="margin-bottom:10px">
      {#each (['pc', 'switch', 'router'] as const) as k}{@const n = ds.filter((x) => x!.type === k).length}{#if n}<span class="pill" style="margin:0 6px 6px 0"><span class="dot" style="background:{TYPES[k].color}"></span>{n} {TYPES[k].label}{n > 1 ? (k === 'switch' ? 'es' : 's') : ''}</span>{/if}{/each}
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
    <h3><span class="dot" style="background:{T.color}"></span>{T.label}</h3>
    <div class="field"><label for="fName">Name</label><input id="fName" type="text" bind:value={d.name} oninput={save} /></div>
    {#if d.type === 'pc'}
      <div class="row">
        <div class="field"><label for="fIp">IP address</label>
          <input id="fIp" type="text" class="mono" class:invalid={bad(d.ifaces.eth0.ip)} bind:value={d.ifaces.eth0.ip} oninput={save} placeholder="192.168.1.10" /></div>
        <div class="field" style="flex:.8"><label for="fPf">Mask</label>{@render prefixSelect(d.ifaces.eth0)}</div>
      </div>
      <div class="field"><label for="fGw">Default gateway</label>
        <input id="fGw" type="text" class="mono" class:invalid={bad(d.gw)} bind:value={d.gw} oninput={save} placeholder="192.168.1.1" /></div>
      <div class="small muted">Port: <span class="mono">eth0</span> · {#if linkAt(d.id, 'eth0')}<span style="color:var(--ok)">connected</span>{:else}not connected{/if}</div>
    {:else if d.type === 'switch'}
      <div class="small muted" style="margin-bottom:8px">Switches forward frames inside one network and need no IP.</div>
      <div style="display:grid;grid-template-columns:repeat(4,1fr);gap:6px">
        {#each T.ports as p}
          {@const o = peer(d.id, p)}
          <div class="pill" title={o ? o.name : 'free'} style="justify-content:center"><span class="dot" style="background:{o ? 'var(--ok)' : 'var(--faint)'}"></span>{p.slice(1)}</div>
        {/each}
      </div>
    {/if}
  </div>

  {#if d.type === 'router'}
    <div class="card">
      <h3>Interfaces</h3>
      {#each T.ports as p}
        {@const o = peer(d.id, p)}
        <div class="iface">
          <div class="head"><b>{T.portLabel(p)}</b><span class="pill"><span class="dot" style="background:{o ? 'var(--ok)' : 'var(--faint)'}"></span>{o ? 'to ' + o.name : 'unplugged'}</span></div>
          <div class="row">
            <div class="field" style="margin:0"><input type="text" class="mono" class:invalid={bad(d.ifaces[p].ip)} bind:value={d.ifaces[p].ip} oninput={save} placeholder="IP address" aria-label="{T.portLabel(p)} IP" /></div>
            <div class="field" style="margin:0;flex:.8">{@render prefixSelect(d.ifaces[p])}</div>
          </div>
        </div>
      {/each}
    </div>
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
      <li>Give each PC an IP, mask and gateway.</li><li>Give the router one IP per connected network.</li><li>Send a ping and watch the packets.</li>
    </ol></div>
{/if}
