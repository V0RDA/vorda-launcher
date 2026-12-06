<script lang="ts">
  // Голова друга картинкой (06.12): заранее отрисованный PNG из кэша по хешу скина (heads.ts). Запрос — только когда
  // карточка видна (IntersectionObserver); до этого и пока рисуется — голова скина по умолчанию, тем же размером.
  // Новая картинка ставится, когда уже декодирована, — без мигания. Ни анимаций, ни 3D-слоёв: одна <img>.
  import { untrack } from 'svelte';
  import type { SkinRef } from '../../bridge';
  import { headUrl, ready } from './heads';

  let { skin, size = 52, dim = false, label = '' }: { skin: SkinRef | null; size?: number; dim?: boolean; label?: string } = $props();
  // рисуем вдвое крупнее показа (чёткость на 125–200 % масштаба Windows), но не больше 192
  const px = $derived(Math.min(192, Math.round(size * Math.min(2, Math.max(1, typeof devicePixelRatio === 'number' ? devicePixelRatio : 1)))));
  let el = $state<HTMLImageElement | null>(null);
  let src = $state<string | null>(null);
  let visible = $state(false);

  $effect(() => {
    const node = el;
    if (!node) return;
    const io = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && ((visible = true), io.disconnect()), { rootMargin: '200px' });
    io.observe(node);
    return () => io.disconnect();
  });
  $effect(() => {
    const ref = skin, n = px;
    // уже в памяти — сразу; иначе по умолчанию (если готова) и ждём видимости
    const cur = untrack(() => src);
    const next = ready(ref, n) ?? cur ?? ready(null, n);
    if (next !== cur) src = next;
    if (!next) void headUrl(null, n).then((u) => untrack(() => !src) && (src = u));
    if (!visible || ready(ref, n)) return;
    let live = true;
    void headUrl(ref, n).then(async (u) => {
      if (!live || u === untrack(() => src)) return;
      const im = new Image();
      im.src = u;
      await im.decode().catch(() => {});
      if (live) src = u;
    });
    return () => (live = false);
  });
</script>

<img bind:this={el} class="hd" class:dim src={src ?? 'data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw=='} width={size} height={size} alt={label} draggable="false" />

<style>
  .hd {
    display: block;
    flex: none;
    image-rendering: pixelated;
    user-select: none;
  }
  .dim {
    filter: grayscale(0.5) brightness(0.8);
  }
</style>
