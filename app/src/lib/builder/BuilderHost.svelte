<script lang="ts">
  // Монтируется один раз (App.svelte): сборщик поверх любого раздела, грузится лениво.
  import { builder } from './builderState.svelte';
</script>

{#if builder.request}
  {#await import('./Builder.svelte') then m}
    {#key builder.request}
      <m.default request={builder.request} onclose={() => builder.close()} />
    {/key}
  {/await}
{/if}
