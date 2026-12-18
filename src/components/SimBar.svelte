<script lang="ts">
  import { sim, SPEEDS, current, atEnd, next, back, toggle, jump, replay, close } from '../lib/sim.svelte';
  import { dev } from '../lib/store.svelte';

  const h = $derived(current());
  const name = (id?: string) => (id ? dev(id)?.name ?? 'removed device' : '');
  const verb: Record<string, string> = { send: 'Sends', forward: 'Switches', route: 'Routes', deliver: 'Delivered', drop: 'Dropped' };
  // Where the reply part starts, so the track can show the two halves.
  const split = $derived(sim.steps.findIndex((x) => x.phase === 'reply'));
</script>

{#if h}
  <div class="simbar" role="region" aria-label="Step-through controls">
    <div class="simtop">
      <span class="phase {h.phase}" class:drop={h.action === 'drop'}>{h.phase === 'request' ? 'Echo request' : 'Echo reply'}</span>
      <b>{name(h.at)}</b>
      <span class="verb">{verb[h.action]}{#if h.to}<span class="faint">&nbsp;→ {name(h.to)}</span>{/if}</span>
      <span class="spacer"></span>
      <span class="mono faint small">{sim.cursor + 1} / {sim.steps.length}</span>
      <button class="iconbtn" onclick={close} title="Close (Esc)" aria-label="Close step-through">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
    <p class="summary" class:bad={h.action === 'drop'} class:good={h.action === 'deliver' && h.phase === 'reply'}>{h.summary}</p>
    <div class="headers mono">
      <span><i>src</i>{h.srcIp || '—'}</span><span><i>dst</i>{h.dstIp}</span><span><i>ttl</i>{h.ttl}</span><span><i>layer</i>{h.layer}</span>
      {#if h.vlan}<span><i>vlan</i>{h.vlan}</span>{/if}{#if h.inPort}<span><i>in</i>{h.inPort}</span>{/if}{#if h.outPort}<span><i>out</i>{h.outPort}</span>{/if}
    </div>
    {#if sim.stale}
      <div class="stale">The network changed after this run, so these hops may be out of date. <button class="btn sm" onclick={replay}>Run again</button></div>
    {/if}
    <div class="controls">
      <button class="iconbtn" onclick={() => jump(0)} disabled={sim.cursor === 0 && sim.t === 0} title="Back to start" aria-label="Back to start">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 5v14M18 6l-8 6 8 6z" /></svg>
      </button>
      <button class="iconbtn" onclick={back} disabled={sim.cursor === 0 && sim.t === 0} title="Previous step (←)" aria-label="Previous step">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 6l-6 6 6 6" /></svg>
      </button>
      <button class="play" onclick={toggle} title="Play / pause (P)" aria-label={sim.playing ? 'Pause' : 'Play'}>
        {#if sim.playing}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1.2" /><rect x="14" y="5" width="4" height="14" rx="1.2" /></svg>
        {:else if atEnd()}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 12a8 8 0 1 0 2.5-5.8M4 4v4h4" /></svg>
        {:else}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.5v13a1 1 0 0 0 1.5.86l10-6.5a1 1 0 0 0 0-1.72l-10-6.5A1 1 0 0 0 8 5.5z" /></svg>
        {/if}
      </button>
      <button class="iconbtn" onclick={next} disabled={atEnd()} title="Next step (→)" aria-label="Next step">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6" /></svg>
      </button>
      <div class="track" role="group" aria-label="Steps">
        {#each sim.steps as x, i}
          <button class="tick {x.phase}" class:split={i === split} class:done={i < sim.cursor} class:cur={i === sim.cursor} class:drop={x.action === 'drop'}
            onclick={() => jump(i)} title="{i + 1}. {name(x.at)}" aria-label="Step {i + 1}">
            {#if i === sim.cursor && x.to}<span class="fill" style="width:{sim.t * 100}%"></span>{/if}
          </button>
        {/each}
      </div>
      <div class="speeds" role="group" aria-label="Speed">
        {#each SPEEDS as s}<button class:on={sim.speed === s} onclick={() => (sim.speed = s)}>{s}×</button>{/each}
      </div>
    </div>
  </div>
{/if}
