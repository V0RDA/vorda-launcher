<script lang="ts">
  // Первый запуск (ТЗ §7.3–7.5): игровой аккаунт → диск для хранилища → «Что любишь?» → 3 сборки под ПК → главная.
  import Icon from '../icons/Icon.svelte';
  import GameAccounts from './GameAccounts.svelte';
  import { call, type Genre, type PackSummary } from '../bridge';
  import { app } from '../state/app.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { GENRES, emptyFilters, fitFor, FIT_LABEL } from '../logic/filters';
  import { gb, plural } from '../logic/text';
  import { sfx } from '../sound/audio';
  import { retryImg } from '../logic/covers';
  import { ui } from '../state/ui.svelte';

  type Step = 'game' | 'disk' | 'genres' | 'picks';
  const STEPS: { id: Step; label: string }[] = [
    { id: 'game', label: 'Аккаунт игры' },
    { id: 'disk', label: 'Где хранить игры' },
    { id: 'genres', label: 'Что любишь' },
    { id: 'picks', label: 'Сборки' },
  ];
  let step = $state<Step>(app.gameAccounts.length ? 'disk' : 'game');
  const idx = $derived(STEPS.findIndex((s) => s.id === step));

  const disks = $derived(app.system?.disks ?? []);
  let disk = $state(app.system?.disks.slice().sort((a, b) => b.freeMb - a.freeMb)[0]?.path ?? 'C:\\');
  let liked = $state<Genre[]>([]);
  let picks = $state<PackSummary[] | null>(null);
  let chosen = $state<string | null>(null);

  function next(s: Step) {
    step = s;
    sfx('page');
  }
  function toggle(g: Genre) {
    liked = liked.includes(g) ? liked.filter((x) => x !== g) : liked.length < 6 ? [...liked, g] : liked;
    sfx(liked.includes(g) ? 'on' : 'off');
  }
  async function loadPicks() {
    next('picks');
    const r = await call('catalog_query', { query: { text: '', filters: { ...emptyFilters(), genres: liked, fitsMyPc: true }, sort: 'fit', offset: 0, limit: 12 } });
    const inst = r.items.filter((p) => p.installable);
    picks = (inst.length >= 3 ? inst : r.items).slice(0, 3);
    chosen = picks[0]?.id ?? null;
  }
  // Переезд: на ПК есть другие лаунчеры со сборками — предложить перенести их вместо подбора (docs/handoff/migrate.md)
  let others = $state<{ count: number; names: string } | null>(null);
  void call('migrate_scan')
    .then((r) => {
      const fresh = r.launchers.flatMap((l) => l.packs.filter((p) => !p.migrated).map(() => l.title));
      if (fresh.length) others = { count: fresh.length, names: [...new Set(fresh)].slice(0, 2).join(' и ') };
    })
    .catch(() => {});
  async function moveIn() {
    try {
      localStorage.setItem('vorda.migrate.offered', '1');
    } catch {
      /* без хранилища предложат ещё раз — не страшно */
    }
    await finish(false);
    ui.open('migrate');
  }

  async function finish(install: boolean) {
    prefs.set('storagePath', disk.replace(/\\?$/, '\\') + 'VORDA');
    prefs.set('likedGenres', liked);
    const p = picks?.find((x) => x.id === chosen);
    if (install && p) await app.install(p.id, p.name);
    prefs.set('onboarded', true);
    sfx('ready');
  }
</script>

<div class="ob">
  <div class="card panel">
    <div class="prog">
      {#each STEPS as s, i (s.id)}
        <span class="ps" class:done={idx > i} class:on={i === idx}><i></i>{s.label}</span>
      {/each}
    </div>

    {#if step === 'game'}
      <div class="st">
        <h1 class="disp">Как будешь играть?</h1>
        <p class="muted">Потом можно поменять в профиле.</p>
        <GameAccounts ondone={() => next('disk')} />
        {#if app.gameAccounts.length}<button class="btn big primary fx" onclick={() => next('disk')}>Дальше</button>{/if}
      </div>
    {:else if step === 'disk'}
      <div class="st">
        <h1 class="disp">Где хранить игры?</h1>
        <p class="muted">Одна сборка занимает 1–4 ГБ.</p>
        <div class="disks" role="radiogroup" aria-label="Диск для хранилища">
          {#each disks as d (d.path)}
            {@const used = d.totalMb ? 1 - d.freeMb / d.totalMb : null}
            <button class="disk fx" role="radio" aria-checked={disk === d.path} class:on={disk === d.path} onclick={() => ((disk = d.path), sfx('select'))}>
              <Icon name="hdd" size={24} />
              <span class="dn"><b>{d.path} · {d.label}</b><span>Свободно {gb(d.freeMb)}{d.totalMb ? ` из ${gb(d.totalMb)}` : ''}</span>{#if used !== null}<span class="bar"><i style:transform="scaleX({used})"></i></span>{/if}</span>
              {#if d.freeMb < 20_000}<span class="tag warn">Мало места</span>{/if}
            </button>
          {/each}
        </div>
        <p class="muted small">Папка: <span class="mono">{disk.replace(/\\?$/, '\\')}VORDA</span></p>
        <button class="btn big primary fx" onclick={() => next('genres')}>Дальше</button>
      </div>
    {:else if step === 'genres'}
      <div class="st">
        <h1 class="disp">Что любишь в Minecraft?</h1>
        <p class="muted">Выбери от 3 до 6 тем.</p>
        {#if others}
          <div class="move">
            <Icon name="swap" size={20} />
            <span><b>Нашли твои сборки в {others.names}: {others.count} шт.</b> Перенесём с модами, мирами и настройками — старый лаунчер не тронем.</span>
            <button class="btn primary fx tight" onclick={moveIn}>Перенести их</button>
          </div>
        {/if}
        <div class="genres">
          {#each GENRES.filter((g) => g.id !== 'other') as g (g.id)}
            <button class="chip fx tight" class:on={liked.includes(g.id)} aria-pressed={liked.includes(g.id)} onclick={() => toggle(g.id)}>{#if liked.includes(g.id)}<Icon name="check" size={14} />{/if}{g.label}</button>
          {/each}
        </div>
        <button class="btn big primary fx" disabled={liked.length < 3} onclick={loadPicks}>{liked.length < 3 ? `Ещё ${3 - liked.length}` : 'Подобрать сборки'}</button>
      </div>
    {:else}
      <div class="st">
        <h1 class="disp">Вот что подойдёт</h1>
        <p class="muted">По твоим темам и железу: {app.system ? `${gb(app.system.ramMb)} памяти, ${app.system.cpuThreads} потоков` : 'ПК ещё не проверен'}.</p>
        {#if !picks}
          <p class="muted"><span class="spin"></span>Подбираем…</p>
        {:else if picks.length === 0}
          <p>Под эти темы ничего не нашлось. Можно выбрать в каталоге самому.</p>
        {:else}
          <div class="picks" role="radiogroup" aria-label="Сборка для установки">
            {#each picks as p (p.id)}
              {@const fit = fitFor(p, app.system)}
              <button class="pick fx" role="radio" aria-checked={chosen === p.id} class:on={chosen === p.id} onclick={() => ((chosen = p.id), sfx('select'))}>
                {#if p.cover}<img src={p.cover} alt="" width="160" height="90" loading="lazy" onerror={retryImg} />{/if}
                <span class="pn"><b>{p.name}</b><span>{p.phrase}</span><span class="tags"><span class="tag">{p.loader} {p.version}</span>{#if p.modCount}<span class="tag">{p.modCount} {plural(p.modCount, ['мод', 'мода', 'модов'])}</span>{/if}<span class="tag {fit === 'good' ? 'ok' : 'warn'}">{FIT_LABEL[fit]}</span></span></span>
              </button>
            {/each}
          </div>
        {/if}
        <div class="row">
          <button class="btn big fx" onclick={() => finish(false)}>Пропустить</button>
          <button class="btn big primary fx" disabled={!chosen} onclick={() => finish(true)}><Icon name="download" />Установить и на главную</button>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .move {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    border: 1px solid var(--ac-line);
    text-align: left;
    font-size: 13px;
    color: var(--ink-2);
  }
  .move b {
    color: var(--ink);
  }
  .ob {
    position: relative;
    z-index: var(--z-page);
    height: 100%;
    display: grid;
    place-items: center;
    padding: 24px;
  }
  .card {
    width: min(640px, 100%);
    padding: 28px;
    border-radius: var(--r3);
    background: rgba(11, 12, 17, 0.9);
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.6);
  }
  .st {
    display: grid;
    gap: 14px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  h1 {
    font-size: 24px;
    font-weight: 700;
  }
  .small {
    font-size: 12px;
  }
  .prog {
    display: flex;
    gap: 6px;
    margin-bottom: 22px;
  }
  .ps {
    flex: 1;
    display: grid;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    color: var(--ink-4);
  }
  .ps i {
    height: 3px;
    border-radius: 2px;
    background: var(--fill-2);
  }
  .ps.done i,
  .ps.on i {
    background: var(--ac);
  }
  .ps.on {
    color: #fff;
  }
  .disks,
  .picks {
    display: grid;
    gap: 8px;
  }
  .disk,
  .pick {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    text-align: left;
  }
  .disk.on,
  .pick.on {
    border-color: var(--ac);
    background: var(--ac-soft);
  }
  .dn,
  .pn {
    flex: 1;
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .dn span,
  .pn > span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .pick img {
    width: 120px;
    height: 68px;
    border-radius: var(--r1);
    object-fit: cover;
    flex: none;
  }
  .tags {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .genres {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .genres .chip {
    height: 40px;
    padding: 0 16px;
    font-size: 14px;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
  .spin {
    display: inline-block;
    width: 14px;
    height: 14px;
    margin-right: 8px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
    vertical-align: -2px;
  }
</style>
