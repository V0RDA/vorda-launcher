<script lang="ts">
  // Объёмная голова скина (концепт 06.12): 7 граней на CSS 3D из PNG скина — без WebGL, сотня карточек не грузит
  // видеокарту. Голова + слой «шапки» (вторая оболочка скина). Скин не загрузился — плоская голова встроенного аватара.
  let { skin, size = 52, dim = false, turn = false }: { skin: string; size?: number; dim?: boolean; turn?: boolean } = $props();
  let ok = $state(true);
  $effect(() => {
    ok = true;
    const im = new Image();
    im.onerror = () => (ok = false);
    im.src = skin;
    return () => (im.onerror = null);
  });
</script>

{#if ok}
  <span class="h3" class:dim class:turn style:--s="{size}px" style:--skin="url({JSON.stringify(skin)})" aria-hidden="true">
    <i class="t"></i><i class="r"></i><i class="l"></i><i class="f"></i><i class="ht"></i><i class="hr"></i><i class="hf"></i>
  </span>
{:else}
  <span class="h3 flat" style:--s="{size}px" aria-hidden="true"></span>
{/if}

<style>
  .h3 {
    position: relative;
    flex: none;
    width: var(--s);
    height: var(--s);
    margin: 0 4px 4px;
    transform-style: preserve-3d;
    transform: rotateX(-14deg) rotateY(-28deg);
    transition: transform 0.5s var(--ease, ease);
  }
  .h3.turn {
    transform: rotateX(-10deg) rotateY(-8deg);
  }
  .h3.dim {
    filter: grayscale(0.5) brightness(0.8);
  }
  .h3.flat {
    border-radius: 10px;
    background: var(--fill-2) url(/avatars/traveler.svg) center / cover;
    transform: none;
  }
  i {
    position: absolute;
    left: 0;
    top: 0;
    width: var(--s);
    height: var(--s);
    background-image: var(--skin);
    background-size: calc(var(--s) * 8) calc(var(--s) * 8);
    image-rendering: pixelated;
    backface-visibility: hidden;
  }
  .f {
    background-position: calc(var(--s) * -1) calc(var(--s) * -1);
    transform: translateZ(calc(var(--s) / 2));
  }
  .r {
    background-position: 0 calc(var(--s) * -1);
    transform: rotateY(-90deg) translateZ(calc(var(--s) / 2));
    filter: brightness(0.82);
  }
  .l {
    background-position: calc(var(--s) * -2) calc(var(--s) * -1);
    transform: rotateY(90deg) translateZ(calc(var(--s) / 2));
    filter: brightness(0.7);
  }
  .t {
    background-position: calc(var(--s) * -1) 0;
    transform: rotateX(90deg) translateZ(calc(var(--s) / 2));
    filter: brightness(1.15);
  }
  .hf,
  .hr,
  .ht {
    --h: calc(var(--s) * 1.125);
    width: var(--h);
    height: var(--h);
    left: calc(var(--s) * -0.0625);
    top: calc(var(--s) * -0.0625);
    background-size: calc(var(--h) * 8) calc(var(--h) * 8);
  }
  .hf {
    background-position: calc(var(--h) * -5) calc(var(--h) * -1);
    transform: translateZ(calc(var(--h) / 2));
  }
  .hr {
    background-position: calc(var(--h) * -4) calc(var(--h) * -1);
    transform: rotateY(-90deg) translateZ(calc(var(--h) / 2));
    filter: brightness(0.82);
  }
  .ht {
    background-position: calc(var(--h) * -5) 0;
    transform: rotateX(90deg) translateZ(calc(var(--h) / 2));
    filter: brightness(1.15);
  }
  @media (prefers-reduced-motion: reduce) {
    .h3 {
      transition-duration: 0.2s;
    }
  }
</style>
