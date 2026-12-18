<script lang="ts">
  import { save } from '../../lib/store.svelte';
  import { maskStr, PREFIXES } from '../../lib/ip';
  let { iface, disabled = false }: { iface: { prefix: number }; disabled?: boolean } = $props();
</script>

<select class="mono prefix" bind:value={iface.prefix} onchange={save} {disabled} aria-label="Mask">
  {#each PREFIXES as p}<option value={p} title={maskStr(p)}>/{p}</option>{/each}
</select>
