<script lang="ts">
  import { sim, jump, start } from '../lib/sim.svelte';
  import { dev, app } from '../lib/store.svelte';
  import { tick } from 'svelte';

  let list: HTMLDivElement;
  const name = (id?: string) => (id ? dev(id)?.name ?? 'removed device' : '');
  // Keep the current step in view.
  $effect(() => {
    sim.cursor;
    tick().then(() => list?.querySelector('.cur')?.scrollIntoView({ block: 'nearest' }));
  });
</script>

<div class="hoplist" bind:this={list}>
  {#if !sim.steps.length}
    <div class="hopempty">
      Use <b>Step through</b> in the ping card to follow a packet one hop at a time and see why each device sends it where it does.
      {#if app.ping.from && app.ping.to}<button class="btn sm" onclick={() => start()}>Step through now</button>{/if}
    </div>
  {:else}
    {#each sim.steps as h, i}
      <button class="hop {h.phase} {h.action}" class:cur={i === sim.cursor} class:future={i > sim.cursor} onclick={() => jump(i)}>
        <span class="n mono">{i + 1}</span>
        <span class="pd" title={h.phase}></span>
        <span class="layer mono">L{h.layer}</span>
        <span class="who">{name(h.at)}</span>
        <span class="what">{h.summary}</span>
        <span class="meta mono">{h.srcIp} → {h.dstIp} · ttl {h.ttl}</span>
      </button>
    {/each}
  {/if}
</div>
