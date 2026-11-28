<script lang="ts">
  // Знаки способов входа. Microsoft — четыре квадрата по брендбуку (#F25022, #7FBA00, #00A4EF, #FFB900, зазор 1/21),
  // без перекраски и обводок. Ely.by — словесный знак «Ely.by» в их зелёном. VORDA — кубик (вход без лицензии).
  import Logo from '../components/Logo.svelte';

  let { brand, size = 24 }: { brand: 'microsoft' | 'elyby' | 'vorda'; size?: number } = $props();
</script>

{#if brand === 'microsoft'}
  <svg class="mk" width={size} height={size} viewBox="0 0 21 21" role="img" aria-label="Microsoft">
    <rect x="0" y="0" width="10" height="10" fill="#F25022" />
    <rect x="11" y="0" width="10" height="10" fill="#7FBA00" />
    <rect x="0" y="11" width="10" height="10" fill="#00A4EF" />
    <rect x="11" y="11" width="10" height="10" fill="#FFB900" />
  </svg>
{:else if brand === 'elyby'}
  <span class="ely" style:width="{size}px" style:height="{size}px" style:font-size="{Math.round(size * 0.36)}px" role="img" aria-label="Ely.by">Ely<i>.by</i></span>
{:else}
  <span class="tile" style:width="{size}px" style:height="{size}px" role="img" aria-label="VORDA"><Logo size={Math.round(size * 0.72)} /></span>
{/if}

<style>
  .mk {
    flex: none;
    display: block;
  }
  .ely {
    flex: none;
    display: inline-grid;
    place-items: center;
    border-radius: 22%;
    background: #207e5c;
    color: #fff;
    font-family: 'Onest', system-ui, sans-serif;
    font-weight: 800;
    letter-spacing: -0.04em;
    line-height: 1;
    white-space: nowrap;
  }
  .ely i {
    font-style: normal;
    opacity: 0.72;
  }
  .tile {
    flex: none;
    display: inline-grid;
    place-items: center;
    border-radius: 22%;
    background: var(--fill-2);
    color: var(--ink-2);
  }
</style>
