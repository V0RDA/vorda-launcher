<script lang="ts">
  // заглушка до общего offscreen-рендера миниатюр (cosmetics-hd)
  let { label = 'Персонаж' }: Record<string, unknown> & { label?: string } = $props();
</script>

<div role="img" aria-label={label}></div>
