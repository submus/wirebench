<script lang="ts">
  import { lab, resetLab, exitLab, saveAnswers, setWidth, openFile } from '../lib/lab.svelte';
  import { renderMarkdown } from '../lib/markdown';
  import PdfView from './PdfView.svelte';

  const def = $derived(lab.def);
  const html = $derived(def ? renderMarkdown(def.instructions) : '');
  const result = (id: string) => lab.results.find((r) => r.id === id);
  const done = $derived(lab.results.filter((r) => r.ok).length);
  const total = $derived(def?.goals.length ?? 0);
  const hasPdf = $derived(lab.pdfName !== '' || lab.pdfMissing);
  let pdfIn: HTMLInputElement;

  // When there is no lab, the panel is only a PDF viewer.
  $effect(() => { if (!def) lab.tab = 'pdf'; });

  function startResize(e: PointerEvent) {
    const x0 = e.clientX, w0 = lab.width;
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => setWidth(w0 + ev.clientX - x0);
    const up = () => { el.removeEventListener('pointermove', move); el.removeEventListener('pointerup', up); };
    el.addEventListener('pointermove', move); el.addEventListener('pointerup', up);
  }
  function close() { if (def) lab.open = false; else exitLab(); }
</script>

<section class="labpanel" style="width:{lab.width}px">
  <div class="labhead">
    <div class="titlecol">
      <div class="eyebrow">{def ? 'Lab' : 'Document'}</div>
      <div class="title">{def ? def.title : lab.pdfName}</div>
      {#if def}
        <div class="meta">
          {#if def.level}<span class="pill">{def.level}</span>{/if}
          {#if def.minutes}<span class="pill">~{def.minutes} min</span>{/if}
          <span class="pill" class:okpill={lab.completed}><span class="dot" style="background:{lab.completed ? 'var(--ok)' : 'var(--warn)'}"></span>{done}/{total} goals</span>
        </div>
      {/if}
    </div>
    <button class="btn icon" title="Hide panel" aria-label="Hide panel" onclick={close}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18" /></svg>
    </button>
  </div>

  {#if def}
    <div class="tabs">
      <button class:on={lab.tab === 'guide'} onclick={() => (lab.tab = 'guide')}>Guide</button>
      <button class:on={lab.tab === 'pdf'} onclick={() => (lab.tab = 'pdf')}>Worksheet{#if !hasPdf}<span class="faint"> (none)</span>{/if}</button>
    </div>
  {/if}

  <div class="labbody">
    {#if def && lab.tab === 'guide'}
      <div class="progress" aria-label="{done} of {total} goals met"><div style="width:{total ? (done / total) * 100 : 0}%"></div></div>
      {#if def.summary}<p class="summary">{def.summary}</p>{/if}
      <div class="md">{@html html}</div>

      <h3 class="sect">Goals <span class="faint">checked live as you work</span></h3>
      <ul class="goals">
        {#each def.goals as g (g.id)}
          {@const r = result(g.id)}
          <li class:ok={r?.ok}>
            <span class="tick" aria-hidden="true">
              {#if r?.ok}<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>{/if}
            </span>
            <div><div>{g.text}</div>{#if r && !r.ok && r.detail}<div class="detail">{r.detail}</div>{/if}</div>
          </li>
        {/each}
      </ul>
      {#if lab.completed}<div class="done">Every goal is met. Finish the questions below to wrap up.</div>{/if}

      {#if def.questions?.length}
        <h3 class="sect">Questions <span class="faint">saved with your progress</span></h3>
        {#each def.questions as q (q.id)}
          <div class="field">
            <label for="q-{q.id}">{q.text}</label>
            <textarea id="q-{q.id}" rows="3" bind:value={lab.answers[q.id]} oninput={saveAnswers} placeholder="Type your answer"></textarea>
          </div>
        {/each}
      {/if}

      <div class="labfoot">
        <button class="btn" onclick={resetLab} title="Put the network back the way the lab started">Reset network</button>
        <button class="btn" onclick={exitLab} title="Close the lab and bring back your own canvas">Leave lab</button>
      </div>
    {:else}
      {#if lab.pdfName}
        <PdfView width={lab.width} />
      {:else}
        <div class="nopdf small muted">
          {#if lab.pdfMissing}<p>This lab has a worksheet, but it could not be loaded. Open it from your computer to read it here.</p>
          {:else}<p>This lab has no worksheet. You can open any PDF to read it beside the topology.</p>{/if}
          <button class="btn" onclick={() => pdfIn.click()}>Open PDF…</button>
        </div>
      {/if}
    {/if}
  </div>
  <input type="file" accept="application/pdf,.pdf" hidden bind:this={pdfIn} onchange={(e) => { const f = (e.target as HTMLInputElement).files?.[0]; if (f) openFile(f).then(() => { if (def) lab.tab = 'pdf'; }); (e.target as HTMLInputElement).value = ''; }} />
  <div class="grip" role="separator" aria-orientation="vertical" aria-label="Resize panel" onpointerdown={startResize}></div>
</section>
