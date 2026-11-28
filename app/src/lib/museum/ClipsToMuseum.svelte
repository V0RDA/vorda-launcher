<!-- Ролики «Киноленты» → Музей: только собранные ролики (MP4 до 8 МБ). Файл отправляет ядро (clips_publish),
     постер рисуем здесь из кадра ролика. Подключается только в сборке с Кинолентой (lib/clips/flag.ts). -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import type { MomentItem } from '../bridge/clips';
  import type { Visibility } from './api';
  import { hall, fitSize } from './hall';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  let { ondone }: { ondone: () => void } = $props();
  let items = $state<MomentItem[] | null>(null);
  let thumbs = $state<Record<string, string>>({});
  let busy = $state<string | null>(null);
  let visibility = $state<Visibility>('all');
  const api = import('../bridge/clips').then((m) => m.clipsApi());

  void api.then(async (a) => {
    const list = (await a.list().catch(() => [] as MomentItem[])).filter((i) => i.rendered);
    items = list;
    for (const it of list) if (it.hasThumb) void a.media(it.id, 'thumb').then((u) => (thumbs = { ...thumbs, [it.id]: u })).catch(() => {});
  });
  onDestroy(() => Object.values(thumbs).forEach((u) => URL.revokeObjectURL(u)));

  async function poster(id: string): Promise<string> {
    const url = thumbs[id];
    if (!url) throw new Error('Нет кадра для обложки — пересобери ролик.');
    const img = new Image();
    img.src = url;
    await img.decode();
    const s = fitSize(img.naturalWidth, img.naturalHeight, 480);
    const c = document.createElement('canvas');
    c.width = s.w;
    c.height = s.h;
    c.getContext('2d')!.drawImage(img, 0, 0, s.w, s.h);
    const blob = await new Promise<Blob | null>((r) => c.toBlob(r, 'image/jpeg', 0.8));
    if (!blob) throw new Error('Не получилось сделать обложку.');
    return await new Promise<string>((r) => {
      const fr = new FileReader();
      fr.onload = () => r(String(fr.result).split(',')[1] ?? '');
      fr.readAsDataURL(blob);
    });
  }

  async function publish(it: MomentItem) {
    if (busy) return;
    busy = it.id;
    try {
      const r = await hall.uploadClip({ clipId: it.id, poster: await poster(it.id), title: it.rendered?.caption || it.caption || 'Момент из игры', visibility, pack: it.pack || null });
      sfx('ready');
      toasts.ok(r.duplicate ? 'Этот ролик уже в Музее' : 'Ролик в Музее', visibility === 'all' ? (r.review === 'approved' ? 'Его видят все.' : 'Команда проверит его — пока видят только друзья.') : 'Его видят твои друзья.');
      ondone();
    } catch (e) {
      toasts.error('Не получилось выложить', e instanceof Error ? e.message : String(e));
    } finally {
      busy = null;
    }
  }
</script>

<div class="ctm">
  <div class="hd">
    <b>Ролики «Киноленты»</b>
    <div class="seg" role="radiogroup" aria-label="Кто увидит ролики">
      <button role="radio" aria-checked={visibility === 'friends'} class:on={visibility === 'friends'} onclick={() => (visibility = 'friends')}>Друзья</button>
      <button role="radio" aria-checked={visibility === 'all'} class:on={visibility === 'all'} onclick={() => (visibility = 'all')}>Весь Музей</button>
    </div>
  </div>
  {#if items === null}
    <p class="muted">Загружаем ролики…</p>
  {:else if !items.length}
    <p class="muted">Собранных роликов нет. Открой «Моменты» в профиле и нажми «Собрать ролик».</p>
  {:else}
    <div class="row">
      {#each items as it (it.id)}
        <div class="it">
          <span class="th" style:background-image={thumbs[it.id] ? `url(${thumbs[it.id]})` : undefined}><Icon name="play" size={20} /></span>
          <b title={it.rendered?.caption || it.caption}>{it.rendered?.caption || it.caption}</b>
          <button class="btn sm primary fx" disabled={!!busy || (it.rendered?.bytes ?? 0) > 8_000_000} onclick={() => publish(it)} title={(it.rendered?.bytes ?? 0) > 8_000_000 ? 'Больше 8 МБ — пересобери покороче или в 720p' : 'Выложить в Музей'}>
            <Icon name={busy === it.id ? 'loader' : 'upload'} size={14} />{busy === it.id ? 'Отправляем…' : 'В Музей'}
          </button>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .ctm {
    display: grid;
    gap: 10px;
  }
  .hd {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .seg {
    display: flex;
    gap: 4px;
  }
  .seg button {
    padding: 5px 10px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }
  .seg button.on {
    border-color: var(--ac);
    background: var(--ac-soft);
  }
  .row {
    display: flex;
    gap: 12px;
    overflow-x: auto;
    padding-bottom: 4px;
  }
  .it {
    flex: 0 0 150px;
    display: grid;
    gap: 6px;
  }
  .th {
    aspect-ratio: 9 / 16;
    border-radius: 12px;
    background: var(--bg-3) center / cover;
    display: grid;
    place-items: center;
    color: #fff;
  }
  .it b {
    font-size: 12.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
