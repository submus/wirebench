<script lang="ts">
  // PDF viewer built on pdf.js, so PDFs look the same in the desktop app and in every browser.
  // "Dark pages" inverts the page colours so a white worksheet does not glare in dark mode.
  import { lab, getPdf } from '../lib/lab.svelte';
  import { onDestroy } from 'svelte';

  let { width }: { width: number } = $props();
  let host: HTMLDivElement;
  let pages = $state(0);
  let error = $state('');
  let zoom = $state(1);
  let dark = $state(localStorage.getItem('wirebench-pdf-dark') !== 'off');
  let doc: import('pdfjs-dist').PDFDocumentProxy | null = null;
  let task: import('pdfjs-dist').PDFDocumentLoadingTask | null = null;
  let renderSeq = 0;

  async function pdfjs() {
    const m = await import('pdfjs-dist/legacy/build/pdf.mjs');
    const worker = (await import('pdfjs-dist/legacy/build/pdf.worker.min.mjs?url')).default;
    m.GlobalWorkerOptions.workerSrc = worker;
    return m;
  }

  async function load(bytes: Uint8Array | null) {
    error = ''; pages = 0;
    await task?.destroy(); task = null; doc = null;
    if (!bytes) return;
    try {
      const m = await pdfjs();
      // pdf.js takes ownership of the buffer it is given, so pass a copy.
      task = m.getDocument({ data: bytes.slice() });
      doc = await task.promise;
      pages = doc.numPages;
      await render();
    } catch (e) { error = `Could not open this PDF (${(e as Error).message})`; }
  }

  async function render() {
    if (!doc || !host) return;
    const seq = ++renderSeq;
    const avail = Math.max(200, width - 32);
    const ratio = window.devicePixelRatio || 1;
    const canvases = host.querySelectorAll('canvas');
    for (let i = 1; i <= doc.numPages; i++) {
      const page = await doc.getPage(i);
      if (seq !== renderSeq) return;
      const base = page.getViewport({ scale: 1 });
      const vp = page.getViewport({ scale: (avail / base.width) * zoom });
      const c = canvases[i - 1];
      if (!c) return;
      c.width = Math.floor(vp.width * ratio); c.height = Math.floor(vp.height * ratio);
      c.style.width = `${Math.floor(vp.width)}px`; c.style.height = `${Math.floor(vp.height)}px`;
      await page.render({ canvas: c, viewport: vp, transform: ratio !== 1 ? [ratio, 0, 0, ratio, 0, 0] : undefined }).promise;
    }
  }

  $effect(() => { lab.pdfRev; load(getPdf()); });
  let resizeT: ReturnType<typeof setTimeout>;
  $effect(() => { width; zoom; pages; clearTimeout(resizeT); resizeT = setTimeout(render, 120); });
  $effect(() => { localStorage.setItem('wirebench-pdf-dark', dark ? 'on' : 'off'); });
  onDestroy(() => { renderSeq++; task?.destroy(); });
</script>

<div class="pdfbar">
  <span class="small muted name" title={lab.pdfName}>{lab.pdfName}</span>
  <button class="btn sm" onclick={() => (zoom = Math.max(0.5, zoom - 0.15))} aria-label="Zoom out">−</button>
  <span class="small mono muted">{Math.round(zoom * 100)}%</span>
  <button class="btn sm" onclick={() => (zoom = Math.min(3, zoom + 0.15))} aria-label="Zoom in">+</button>
  <button class="btn sm" class:on={dark} onclick={() => (dark = !dark)} title="Invert page colours for reading in the dark">Dark pages</button>
</div>
<div class="pdfpages" class:dark bind:this={host}>
  {#if error}<div class="small" style="color:var(--bad);padding:16px">{error}</div>{/if}
  {#each Array(pages) as _, i (i)}<canvas aria-label="Page {i + 1}"></canvas>{/each}
</div>
