<!-- Облако VORDA+ на странице сборки (docs/features/cloud-worlds.md, концепт 1A): место в облаке, каждый мир — сохранён ли,
     когда и с какого ПК; «Сохранить», «Копии», «На Витрину». Конфликт двух ПК — выбор прямо в строке, ничего не теряется.
     Без VORDA+ — предложение подписки; после её конца облако ещё graceDays доступно для скачивания. -->
<script lang="ts">
  import Icon from '../icons/Icon.svelte';
  import { relTime } from '../logic/text';
  import { cloud, bytes, keyOf, type Outcome } from './cloud.svelte';
  import CloudHistory from './CloudHistory.svelte';
  import ShowcasePublish from './ShowcasePublish.svelte';
  import type { WorldSave } from '../bridge';
  import { wallet } from '../state/wallet.svelte';
  import { toasts } from '../state/toasts.svelte';

  let { slug, worlds, packName, mc }: { slug: string; worlds: WorldSave[]; packName: string; mc: string } = $props();

  let history = $state<string | null>(null);
  let publish = $state<string | null>(null);
  let showPlus = $state(false);
  const PlusSheet = () => import('../shell/PlusSheet.svelte');

  $effect(() => {
    const s = slug;
    void cloud.start();
    void cloud.refresh(s);
  });

  const ov = $derived(cloud.overview);
  const plus = $derived(!!ov?.plus.active);
  const grace = $derived(!plus && !!ov?.plus.graceUntil);
  const local = $derived(cloud.local[slug] ?? []);
  const used = $derived(ov ? Math.min(1, ov.quota.used / Math.max(1, ov.quota.limit)) : 0);

  function rowOf(folder: string) {
    const l = local.find((x) => x.folder === folder);
    const c = cloud.cloudOf(slug, folder);
    const p = cloud.progress[keyOf(slug, folder)];
    const pend: Outcome | undefined = cloud.pending[keyOf(slug, folder)];
    return { l, c, p, pend };
  }
  /** «Оставить обе»: облачную — рядом новым миром, эту — в облако поверх (прежняя копия облака хранится ещё 30 дней). */
  async function keepBoth(folder: string, version: string) {
    await cloud.restore(slug, folder, version, `${folder} (облако)`);
    await cloud.sync(slug, folder, { resolve: 'mine' });
  }
  const pct = (d: number, t: number) => (t ? Math.round((d / t) * 100) : 0);
  const STAGE: Record<string, string> = { scan: 'Смотрим, что изменилось', upload: 'Отправляем', commit: 'Проверяем', download: 'Скачиваем', unpack: 'Собираем мир' };
</script>

<section class="cs panel" aria-label="Облако VORDA+">
  <header>
    <span class="t"><Icon name="cloud" size={18} /><b>Облако миров</b>{#if plus}<span class="badge">VORDA+</span>{/if}</span>
    {#if ov && (plus || grace)}
      <span class="meter" title="Занято в облаке">
        <span class="bar"><i style:width="{Math.round(used * 100)}%" class:full={used > 0.9}></i></span>
        <span class="mono">{bytes(ov.quota.used)} из {bytes(ov.quota.limit)} · храним {ov.quota.keep} последних копий</span>
      </span>
    {/if}
  </header>

  {#if cloud.error}
    <p class="muted"><Icon name="alert" size={14} />{cloud.error}</p>
  {:else if !ov}
    <p class="muted">Смотрим облако…</p>
  {:else if !plus && !grace}
    <div class="offer">
      <span><b>{ov.offer?.title ?? 'Облачные миры — с VORDA+'}</b><small>{ov.offer?.text ?? ''}</small>{#if ov.hidden}<small>В облаке ждут {ov.hidden} мир(а) — вернутся с подпиской.</small>{/if}</span>
      <button class="btn primary fx" onclick={() => (showPlus = true)}>Оформить VORDA+</button>
    </div>
  {:else}
    {#if grace}<p class="warn"><Icon name="clock" size={14} />VORDA+ закончилась: копии можно скачать до {new Date(ov.plus.graceUntil!).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' })}, новые не сохраняются.</p>{/if}
    <div class="rows">
      {#each worlds as w (w.id)}
        {@const r = rowOf(w.id)}
        <div class="row" class:conflict={r.pend?.result === 'conflict'}>
          <span class="wn">
            <b>{w.name}</b>
            {#if r.p}
              <span class="prog"><span class="bar"><i style:width="{pct(r.p.doneBytes, r.p.totalBytes)}%"></i></span>{STAGE[r.p.stage] ?? r.p.stage} · {bytes(r.p.doneBytes)} из {bytes(r.p.totalBytes)}</span>
            {:else if r.pend?.result === 'conflict'}
              <span class="bad">Мир меняли и здесь, и на «{r.pend.cloud.device.name ?? 'другом ПК'}» ({relTime(Date.parse(r.pend.cloud.createdAt))}). Какую версию оставить?</span>
            {:else if r.pend?.result === 'cloudNewer'}
              <span>В облаке новее — с «{r.pend.cloud.device.name ?? 'другого ПК'}», {relTime(Date.parse(r.pend.cloud.createdAt))}.</span>
            {:else if r.l?.busy}
              <span>Мир открыт в игре — сохраним, когда выйдешь.</span>
            {:else if r.c?.head}
              <span>В облаке · {relTime(Date.parse(r.c.head.createdAt))}{#if r.c.head.device.name} · {r.c.head.device.name}{/if} · {r.c.versions} копий</span>
            {:else}
              <span class="muted">Только на этом ПК</span>
            {/if}
          </span>
          <span class="acts">
            {#if r.pend?.result === 'conflict'}
              <button class="btn sm primary fx" disabled={!plus} onclick={() => cloud.sync(slug, w.id, { resolve: 'mine' })}>Оставить эту</button>
              <button class="btn sm glass fx" onclick={() => r.pend?.result === 'conflict' && cloud.restore(slug, w.id, r.pend.cloud.id, null)}>Взять из облака</button>
              <button class="btn sm ghost fx" onclick={() => r.pend?.result === 'conflict' && keepBoth(w.id, r.pend.cloud.id)}>Оставить обе</button>
            {:else if r.pend?.result === 'cloudNewer'}
              <button class="btn sm primary fx" onclick={() => r.pend?.result === 'cloudNewer' && cloud.restore(slug, w.id, r.pend.cloud.id, null)}>Скачать</button>
            {:else}
              <button class="btn sm fx" class:primary={!r.c} disabled={!plus || !!r.p || r.l?.busy} onclick={() => cloud.sync(slug, w.id)}><Icon name="cloud" size={14} />{r.c ? 'Сохранить' : 'В облако'}</button>
              {#if r.c}<button class="btn sm ghost fx" onclick={() => (history = w.id)}><Icon name="history" size={14} />Копии</button>{/if}
            {/if}
            <button class="btn sm ghost fx" disabled={!!r.p || r.l?.busy} onclick={() => (publish = w.id)} title="Показать мир всем в Музее"><Icon name="globe" size={14} />На Витрину</button>
          </span>
        </div>
      {/each}
    </div>
    <p class="note"><Icon name="info" size={13} />Включённые миры сохраняются сами, когда закрываешь игру: уходят только изменившиеся части. Перед заменой мира прежний ложится в Машину времени.</p>
  {/if}
</section>

{#if history}
  {@const c = cloud.cloudOf(slug, history)}
  {#if c}<CloudHistory {slug} folder={history} world={c} canWrite={plus} onclose={() => (history = null)} />{/if}
{/if}
{#if publish}<ShowcasePublish {slug} folder={publish} {packName} {mc} onclose={() => (publish = null)} />{/if}
{#if showPlus}
  {#await PlusSheet() then M}
    <M.default
      onclose={() => ((showPlus = false), void cloud.refresh(slug))}
      ontopup={(months: number, rub: number) => ((showPlus = false), void wallet.topup(rub, { plusMonths: months }))}
      onshort={(n: number) => (toasts.error('Не хватает вордов', `Пополни баланс на ${n} — и оформи VORDA+.`), (showPlus = false))}
    />
  {/await}
{/if}

<style>
  .cs {
    display: grid;
    gap: 12px;
    margin-top: 14px;
    padding: 16px;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .t {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .badge {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--ac-soft);
    color: var(--ac);
    font-size: 11.5px;
    font-weight: 600;
  }
  .meter {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    color: var(--ink-3);
    font-size: 12px;
  }
  .bar {
    display: inline-block;
    width: 120px;
    height: 6px;
    border-radius: 99px;
    background: var(--fill);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--ac);
    transition: width 0.3s;
  }
  .bar i.full {
    background: var(--warn);
  }
  .rows {
    display: grid;
    gap: 6px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--fill);
  }
  .row.conflict {
    outline: 1px solid var(--warn);
  }
  .wn {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .wn > span {
    color: var(--ink-3);
    font-size: 12.5px;
  }
  .prog {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .offer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .offer span {
    display: grid;
    gap: 4px;
  }
  .offer small,
  .note {
    color: var(--ink-3);
    font-size: 12.5px;
  }
  .note,
  .warn,
  .muted {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 0;
  }
  .warn,
  .bad {
    color: var(--warn) !important;
  }
  @media (prefers-reduced-motion: reduce) {
    .bar i {
      transition: none;
    }
  }
</style>
