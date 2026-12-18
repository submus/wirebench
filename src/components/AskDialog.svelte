<script lang="ts">
  import { ask, answer } from '../lib/dialog.svelte';
  let box: HTMLDivElement;
  $effect(() => { box?.querySelector<HTMLButtonElement>('button.primary')?.focus(); });
  function key(e: KeyboardEvent) { if (e.key === 'Escape') { e.stopPropagation(); answer('cancel'); } }
</script>

<svelte:window onkeydown={key} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && answer('cancel')}>
  <div class="modal ask" role="alertdialog" aria-modal="true" aria-labelledby="askTitle" bind:this={box}>
    <div class="modalhead"><div><h2 id="askTitle">{ask.title}</h2><div class="muted">{ask.body}</div></div></div>
    <div class="modalfoot">
      <div class="spacer"></div>
      {#each ask.choices as c}
        <button class="btn" class:primary={c.primary} class:danger={c.danger} onclick={() => answer(c.value)}>{c.label}</button>
      {/each}
    </div>
  </div>
</div>
