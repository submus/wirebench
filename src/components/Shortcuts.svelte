<script lang="ts">
  let { MOD, mac, onclose }: { MOD: string; mac: boolean; onclose: () => void } = $props();
  const S = $derived(mac ? '⇧' : 'Shift+');
  const groups = $derived<[string, [string, string][]][]>([
    ['File', [[`${MOD}S`, 'Save'], [`${S}${MOD}S`, 'Save as'], [`${MOD}O`, 'Open'], [`${MOD}N`, 'New (desktop app)']]],
    ['Edit', [[`${MOD}Z`, 'Undo'], [mac ? '⇧⌘Z' : 'Ctrl+Y', 'Redo'], [`${MOD}C / ${MOD}X / ${MOD}V`, 'Copy, cut, paste'], [`${MOD}D`, 'Duplicate'], [`${MOD}A`, 'Select all'], ['Del', 'Remove selection'], ['Arrows', 'Nudge (hold Shift for bigger steps)']]],
    ['Canvas', [['V / C', 'Select / Cable tool'], ['Drag empty space', 'Box select'], [`Shift+click`, 'Add or remove from selection'], ['Space+drag, right-drag', 'Pan'], ['Scroll, pinch', 'Zoom'], [`${MOD}+ / ${MOD}−`, 'Zoom in / out'], [`${MOD}0`, 'Zoom to 100%'], ['F', 'Fit everything'], ['M', 'Show or hide the overview map'], ['T', 'Terminal for the selected device'], ['Esc', 'Cancel / clear selection']]],
    ['Step through a ping', [['P', 'Play / pause'], ['← / →', 'Previous / next step'], ['Esc', 'Close the step-through controls']]],
  ]);
</script>

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="modal shortcuts" role="dialog" aria-modal="true" aria-labelledby="scTitle">
    <div class="modalhead"><div><h2 id="scTitle">Keyboard shortcuts</h2></div><button class="btn icon" onclick={onclose} aria-label="Close">✕</button></div>
    <div class="scgrid">
      {#each groups as [title, rows]}
        <div><h3>{title}</h3>
          {#each rows as [keys, what]}<div class="scrow"><span>{what}</span><kbd>{keys}</kbd></div>{/each}
        </div>
      {/each}
    </div>
  </div>
</div>
