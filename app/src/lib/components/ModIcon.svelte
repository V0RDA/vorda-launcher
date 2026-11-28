<script lang="ts" module>
  // Иконка мода (28.11, «у части модов зелёный пазл»): картинка проекта Modrinth/CurseForge, лениво. В РФ соединения с
  // cdn.modrinth.com «замерзают» (docs/handoff/ru-speed.md) — если картинка не пришла за 5 с или упала, берём тот же файл
  // через зеркало VORDA (playvorda.ru/mirror/cdn.modrinth.com/…). Нет иконки вовсе — монограмма в цвет мода, не пазл.
  // Что не загрузилось — запоминаем на время работы лаунчера: следующая карточка сразу идёт в зеркало или к монограмме.
  const MIRROR = 'https://playvorda.ru/mirror/';
  const SLOW_MS = 5000;
  const failed = new Set<string>();

  /** Адрес картинки через зеркало VORDA (только CDN Modrinth: файлы CurseForge зеркалить нельзя — их правила). */
  export function mirrorOf(src: string): string | null {
    const m = /^https:\/\/cdn\.modrinth\.com\/(.+)$/.exec(src);
    return m ? `${MIRROR}cdn.modrinth.com/${m[1]}` : null;
  }

  /** Первые буквы названия: «Create: Diesel Generators» → «CD», «Jade» → «Ja». */
  export function monogram(title: string): string {
    const words = title.replace(/['’]/g, '').replace(/[[\]"():!.,]/g, ' ').split(/[\s_-]+/).filter((w) => /[\p{L}\p{N}]/u.test(w));
    if (!words.length) return '?';
    if (words.length === 1) return words[0].slice(0, 2).replace(/^(.)(.?)/u, (_, a: string, b: string) => a.toUpperCase() + b.toLowerCase());
    return (words[0][0] + words[1][0]).toUpperCase();
  }

  /** Стабильный оттенок по названию — у одного мода всегда один цвет. */
  export function hueOf(title: string): number {
    let h = 2166136261;
    for (const ch of title.toLowerCase()) h = Math.imul(h ^ ch.codePointAt(0)!, 16777619);
    return (h >>> 0) % 360;
  }

  /** Очередь адресов для картинки: оригинал, затем зеркало; уже упавшие — пропускаем. */
  export function sourcesOf(src: string | null | undefined): string[] {
    if (!src || !/^(https:|data:image\/)/.test(src)) return [];
    const list = [src, mirrorOf(src)].filter((x): x is string => !!x);
    return list.filter((x) => !failed.has(x));
  }
</script>

<script lang="ts">
  let { src, title, size = 28, radius = 8 }: { src: string | null | undefined; title: string; size?: number; radius?: number } = $props();

  let step = $state(0);
  let loaded = $state(false);
  const list = $derived(sourcesOf(src));
  const url = $derived(list[step] ?? null);

  // Новый src — заново с первого адреса
  $effect(() => {
    void src;
    step = 0;
    loaded = false;
  });

  // «Заморозка»: картинка не пришла за SLOW_MS — следующий адрес (обычно зеркало)
  $effect(() => {
    if (!url || loaded) return;
    const current = url;
    const t = setTimeout(() => {
      if (!loaded && url === current && step + 1 < list.length) step += 1;
    }, SLOW_MS);
    return () => clearTimeout(t);
  });

  function fail() {
    if (url) failed.add(url);
    step += 1;
  }
</script>

<span class="mi" style:--s="{size}px" style:--r="{radius}px" style:--h={hueOf(title)} aria-hidden="true">
  {#if url}
    <img src={url} alt="" width={size} height={size} loading="lazy" decoding="async" class:on={loaded} onload={() => (loaded = true)} onerror={fail} />
  {/if}
  {#if !url || !loaded}
    <b class="mono" class:wait={!!url} style:font-size="{Math.max(9, Math.round(size * 0.38))}px">{monogram(title)}</b>
  {/if}
</span>

<style>
  .mi {
    position: relative;
    flex: none;
    display: grid;
    place-items: center;
    width: var(--s);
    height: var(--s);
    border-radius: var(--r);
    overflow: hidden;
    background:
      radial-gradient(120% 90% at 20% 10%, hsl(var(--h) 70% 62% / 0.55), transparent 60%),
      linear-gradient(150deg, hsl(var(--h) 45% 30%), hsl(calc(var(--h) + 40) 50% 16%));
    box-shadow: inset 0 0 0 1px hsl(var(--h) 60% 70% / 0.22);
  }
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    image-rendering: pixelated;
    opacity: 0;
    transition: opacity 0.25s var(--ease, ease);
  }
  img.on {
    opacity: 1;
  }
  b {
    position: relative;
    color: hsl(var(--h) 90% 92%);
    letter-spacing: 0.02em;
    line-height: 1;
    text-shadow: 0 1px 0 rgba(0, 0, 0, 0.35);
    user-select: none;
  }
  /* пока картинка в пути — монограмма приглушена, без мигания */
  b.wait {
    opacity: 0.55;
  }
</style>
