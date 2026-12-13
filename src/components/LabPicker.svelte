<script lang="ts">
  import { lab, BUILTIN_LABS, openBuiltin, openFile } from '../lib/lab.svelte';
  let fileIn: HTMLInputElement;
  const close = () => (lab.picker = false);
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && close()} />
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={close}>
  <div class="modal" role="dialog" aria-modal="true" aria-label="Labs" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="modalhead">
      <div><h2>Labs</h2><div class="small muted">Guided exercises: a starting network, instructions and goals that check themselves.</div></div>
      <button class="btn icon" aria-label="Close" onclick={close}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18" /></svg></button>
    </div>
    {#if lab.def}<div class="warnline small">Opening another lab replaces the current lab network. Your own canvas stays saved until you leave the lab.</div>{/if}
    <div class="labcards">
      {#each BUILTIN_LABS as l (l.file)}
        <button class="labcard" onclick={() => openBuiltin(l.file)}>
          <div class="t">{l.title}</div>
          <div class="small muted">{l.summary}</div>
          <div class="meta"><span class="pill">{l.level}</span><span class="pill">~{l.minutes} min</span><span class="pill">PDF worksheet</span></div>
        </button>
      {/each}
    </div>
    <div class="modalfoot">
      <button class="btn primary" onclick={() => fileIn.click()}>Open lab or PDF…</button>
      <span class="small muted">Lab files end in <span class="mono">.wblab</span>. A PDF opens on its own beside the canvas.</span>
    </div>
    <input type="file" accept=".wblab,application/json,application/pdf,.pdf" hidden bind:this={fileIn}
      onchange={(e) => { const f = (e.target as HTMLInputElement).files?.[0]; if (f) openFile(f); (e.target as HTMLInputElement).value = ''; }} />
  </div>
</div>
