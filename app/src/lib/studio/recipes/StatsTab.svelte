<script lang="ts">
  // Студия: recipes — «Характеристики»: оружие, броня, инструменты и магия выбранного мода с числами из живой игры
  // (снимок агента VORDA Balance), правка урона, брони и прочности с «было → стало» и местом в сборке, и настройки
  // баланса из конфигов. Без снимка — ванильная таблица; чего не знаем — «не прочитано», без догадок.
  import Icon from '$lib/icons/Icon.svelte';
  import { Stepper, Segmented } from '$lib/ui';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { layer } from '$lib/actions/layer';

  /** Окно предмета — в body: у предков Студии есть transform, и fixed считался бы от них */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }
  import { STAT_GROUPS, fmtNum, humanKey, keySection, paramStat, placeAfter, setStat, statDraft, statInt, statLabel, vsText } from './logic';
  import type { StatItem, StatMod, StatPatchState, StatPool, StatSetting } from './types';

  const c = useCtx();
  let text = $state('');
  let mods = $state<StatMod[]>([]);
  let sel = $state<string>('');
  let items = $state<StatItem[]>([]);
  let settings = $state<StatSetting[]>([]);
  let pools = $state<Record<string, number[]>>({});
  let find = $state('');
  let showAll = $state(false);
  let busy = $state(false);
  let open = $state<string>('');
  /** Фильтр групп: '' — все */
  let only = $state<string>('');
  let onlyEdited = $state(false);
  let fold = $state<Record<string, boolean>>({});
  let modsAll = $state(false);
  let verifyOpen = $state(false);
  let seq = 0;
  let mseq = 0;

  async function loadMods() {
    const my = ++mseq;
    try {
      const p = await c.query<StatMod>({ what: 'statmods', text });
      if (my !== mseq) return;
      mods = p.rows;
      if (!sel || !mods.some((m) => m.id === sel)) sel = mods.find((m) => m.id !== 'minecraft')?.id ?? mods[0]?.id ?? '';
    } catch {
      mods = [];
    }
  }
  async function loadMod() {
    if (!sel) return;
    const my = ++seq;
    busy = true;
    try {
      const p = await c.query<StatItem | StatSetting>({ what: 'stats', filter: sel, text: find, limit: 3000 });
      if (my !== seq) return;
      items = p.rows.filter((r): r is StatItem => r.kind === 'item');
      settings = p.rows.filter((r): r is StatSetting => r.kind === 'config');
    } catch {
      items = [];
      settings = [];
    } finally {
      if (my === seq) busy = false;
    }
  }
  async function loadPools() {
    try {
      const p = await c.query<StatPool>({ what: 'statpool', limit: 300 });
      pools = Object.fromEntries(p.rows.map((r) => [`${r.group}|${r.stat}`, r.values]));
    } catch {
      pools = {};
    }
  }
  $effect(() => {
    void c.rev;
    void text;
    const t = setTimeout(() => loadMods(), 200);
    return () => clearTimeout(t);
  });
  $effect(() => {
    void c.rev;
    void sel;
    void find;
    const t = setTimeout(() => loadMod(), 150);
    return () => clearTimeout(t);
  });
  $effect(() => {
    void c.rev;
    void loadPools();
  });
  $effect(() => {
    if (!c.snap) void c.snapStatus();
  });

  const snap = $derived(c.snap);
  const fromGame = $derived(snap?.state === 'ready' || snap?.state === 'stale');
  const mod = $derived(mods.find((m) => m.id === sel));
  const groups = $derived(Object.keys(STAT_GROUPS).map((g) => ({ g, list: items.filter((i) => i.group === g) })).filter((x) => x.list.length));
  const statSettings = $derived(settings.filter((s) => s.stat));
  const otherSettings = $derived(settings.filter((s) => !s.stat));
  const unread = $derived(items.filter((i) => !Object.keys(i.stats).length).length);
  const drafts = $derived(c.spec.stats?.length ?? 0);
  const anyEdited = $derived(items.some((i) => edited(i) || patched(i)));
  const shownGroups = $derived(
    groups
      .filter((x) => !only || x.g === only)
      .map((x) => ({ ...x, list: onlyEdited ? x.list.filter((i) => edited(i) || patched(i)) : x.list }))
      .filter((x) => x.list.length),
  );
  const opened = $derived(items.find((i) => i.id === open));
  const modsShown = $derived(modsAll || text ? mods : mods.slice(0, 18));
  const badPatches = $derived(snap?.patches?.filter((p) => p.state !== 'applied').length ?? 0);
  $effect(() => {
    if (only && !groups.some((x) => x.g === only)) only = '';
  });

  const ORDER = ['damage', 'speed', 'armor', 'toughness', 'knockback', 'durability', 'mining'];
  const keysOf = (i: StatItem) => [...ORDER.filter((k) => k in i.stats), ...Object.keys(i.stats).filter((k) => !ORDER.includes(k)).sort()];

  /** Значение для показа с учётом черновика: [сейчас в игре, станет (если правится)] */
  function shown(i: StatItem, k: string): { now: number; next: number | null } {
    const now = i.stats[k];
    const info = i.edit?.[k];
    const d = info ? statDraft(c.spec, i.id, info.param) : undefined;
    return { now, next: d && info ? Math.round((d.to + info.base) * 1000) / 1000 : null };
  }
  function edit(i: StatItem, k: string, n: number) {
    const info = i.edit?.[k];
    if (!info || !Number.isFinite(n)) return;
    // «исходное» — значение без патча (если предмет уже правили) — с ним сравнивает setStat
    c.set(setStat($state.snapshot(c.spec), i.id, info, n));
  }
  function reset(i: StatItem) {
    const params = new Set(Object.values(i.edit ?? {}).map((e) => e.param));
    c.set({ ...$state.snapshot(c.spec), stats: (c.spec.stats ?? []).filter((e) => !(e.id === i.id && params.has(e.param))) });
  }
  /**
   * «Было → стало» для одной характеристики: было — без патча (в снимке уже может стоять применённое число),
   * стало — черновик или то, что сейчас в игре; место — среди предметов той же группы во всей сборке.
   */
  function compare(i: StatItem, k: string) {
    const s = shown(i, k);
    const was = i.was?.[k] ?? s.now;
    // патч уже в игре, а строки в черновике нет — «Применить» его уберёт: станет исходное
    const next = s.next ?? was;
    const pool = pools[`${i.group}|${k}`] ?? [];
    const a = pool.length ? placeAfter(pool, s.now, was) : null;
    const b = pool.length ? placeAfter(pool, s.now, next) : null;
    return { was, next, moved: Math.abs(next - was) > 1e-9, placeWas: a?.place ?? null, place: b?.place ?? null, total: b?.total ?? null };
  }
  /** Урон в секунду (урон × скорость атаки): было и станет */
  function dps(i: StatItem) {
    if (i.stats.damage == null || i.stats.speed == null) return null;
    const d = compare(i, 'damage');
    const sp = compare(i, 'speed');
    const r = (x: number) => Math.round(x * 100) / 100;
    return { was: r(d.was * sp.was), next: r(d.next * sp.next) };
  }
  const groupOf = (g: string) => STAT_GROUPS[g]?.toLowerCase() ?? '';
  const changedKeys = (i: StatItem) => keysOf(i).filter((k) => compare(i, k).moved);
  const edited = (i: StatItem) => Object.values(i.edit ?? {}).some((e) => statDraft(c.spec, i.id, e.param));
  const patched = (i: StatItem) => Object.keys(i.was ?? {}).length > 0;

  const secs = (ms?: number | null) => (ms ? `${Math.round(ms / 1000)} с` : '');
  const at = (iso?: string | null) => (iso ? new Date(iso).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' }) : '');
  const STATE: Record<StatPatchState['state'], string> = {
    applied: 'встало',
    stale: 'устарело',
    missing: 'нет в сборке',
    unsupported: 'не правится',
    invalid: 'ошибка в правке',
  };
  const paramLabel = (p: string) => {
    const { key } = paramStat(p);
    return key === 'stack' ? 'стопка' : statLabel(key).toLowerCase();
  };
  // агент отдаёт сырое число — показываем как в подсказке игры (урон +1, скорость +4)
  const verdict = (p: StatPatchState) => (p.state === 'applied' ? `в игре ${fmtNum((p.to ?? 0) + paramStat(p.param).base)}` : (p.reason ?? ''));

  const where = (s: StatSetting) => {
    const p = s.places.find((x) => x.scope === 'world') ?? s.places.find((x) => x.scope === 'config') ?? s.places[0];
    return p ? (p.scope === 'world' ? `мир «${p.world}»` : p.scope === 'defaults' ? 'для новых миров' : 'config') : '';
  };
  const rangeText = (s: StatSetting) => {
    if (!s.range) return '';
    const [lo, hi] = s.range;
    if (lo != null && hi != null) return `${fmtNum(lo)} … ${fmtNum(hi)}`;
    if (lo != null) return `от ${fmtNum(lo)}`;
    if (hi != null) return `до ${fmtNum(hi)}`;
    return '';
  };
  const groupBadge = (m: StatMod) =>
    Object.entries(m.groups)
      .map(([g, n]) => `${STAT_GROUPS[g]?.split(' ')[0].toLowerCase()} ${n}`)
      .join(' · ');
</script>

<div class="card snapbar" class:warn={snap?.state === 'stale' || snap?.state === 'error'} role="status" aria-live="polite">
  {#if !snap}
    <span class="muted small">Проверяю снимок…</span>
  {:else if snap.state === 'unsupported'}
    <Icon name="info" size={16} />
    <span class="small">{snap.reason}</span>
  {:else if snap.state === 'running'}
    <Icon name="loader" size={16} />
    <div class="grow">
      <b>Снимаю числа из игры… {secs(snap.elapsedMs)}</b>
      <small>Сборка тихо запускается сервером без мира и сразу закрывается. Обычно 15–20 с.</small>
      <div class="bar" aria-hidden="true"><i></i></div>
    </div>
  {:else if snap.state === 'none' || snap.state === 'error'}
    <Icon name={snap.state === 'error' ? 'alert' : 'sparkles'} size={16} />
    <div class="grow">
      <b>{snap.state === 'error' ? 'Снимок не получился' : 'Точные числа — из самой игры'}</b>
      <small>{snap.state === 'error' ? snap.error : 'Урон, броню и прочность модовых предметов игра считает при запуске. Сними снимок: сборка тихо запустится сервером без мира (≈15–20 с), и здесь будут числа всех предметов — их же можно править.'}</small>
    </div>
    <button class="btn sm" onclick={() => c.snapStatus(true)}><Icon name="refresh" size={13} />{snap.state === 'error' ? 'Повторить' : 'Снять снимок'}</button>
  {:else}
    <Icon name={snap.state === 'stale' ? 'alert' : 'check'} size={16} />
    <div class="grow">
      <b>{snap.state === 'stale' ? 'Сборка изменилась после снимка' : 'Числа из игры'}</b>
      <small>
        {snap.state === 'stale' ? 'Моды, конфиги или правки поменялись — числа могут быть старыми. ' : ''}Снимок {at(snap.at)}{snap.ms ? ` за ${secs(snap.ms)}` : ''} · предметов {snap.items ?? '—'}{snap.agentInPack ? ' · агент в сборке' : ''}
      </small>
    </div>
    <button class="btn sm ghost" onclick={() => c.snapStatus(true)}><Icon name="refresh" size={13} />{snap.state === 'stale' ? 'Обновить снимок' : 'Снять заново'}</button>
  {/if}
</div>

{#if snap?.patches?.length && snap.state !== 'running'}
  {@const okN = snap.patches.length - badPatches}
  <div class="card verify" class:bad={badPatches > 0}>
    <button class="fold" onclick={() => (verifyOpen = !verifyOpen)} aria-expanded={verifyOpen || badPatches > 0}>
      <Icon name={badPatches ? 'alert' : 'check'} size={15} />
      <b>Проверка в игре</b>
      <span class="muted small">{okN} из {snap.patches.length} правок встали{badPatches ? ` · не встали ${badPatches}` : ''}{snap.state === 'stale' ? ' · снимок старше сборки' : ''}</span>
      <span class="grow"></span>
      <Icon name={verifyOpen || badPatches ? 'up' : 'down'} size={14} />
    </button>
    {#if verifyOpen || badPatches > 0}
      <div class="vlist">
        {#each snap.patches as p (p.file + p.index)}
          <div class="vr" class:bad={p.state !== 'applied'}>
            <ItemIcon id={p.id} size={22} />
            <span class="nm"><b>{c.name(p.id)}</b><small>{paramLabel(p.param)}</small></span>
            <span class="st">{STATE[p.state] ?? p.state}</span>
            <span class="why small">{verdict(p)}</span>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<div class="card mods">
  <div class="mhd">
    <span class="lbl">Мод</span>
    <div class="search"><Icon name="search" size={14} /><input class="input" bind:value={text} placeholder="Найти мод" /></div>
    <span class="muted small">{mods.length}</span>
  </div>
  <div class="chips" role="radiogroup" aria-label="Мод">
    {#each modsShown as m (m.id)}
      <button class="mchip" role="radio" aria-checked={sel === m.id} class:on={sel === m.id} onclick={() => (sel = m.id)} title={`${groupBadge(m) || 'без предметов'}${m.statSettings ? ` · настроек баланса ${m.statSettings}` : ''}`}>
        <b>{m.name}</b>
        <small>{Object.values(m.groups).reduce((a, b) => a + b, 0) || (m.statSettings ? `настроек ${m.statSettings}` : '')}</small>
      </button>
    {:else}
      <p class="small muted">{c.progress ? 'Читаю моды…' : 'Ни у одного мода не нашлось оружия, брони, инструментов, магии или настроек.'}</p>
    {/each}
    {#if !text && mods.length > 18}
      <button class="btn sm ghost" onclick={() => (modsAll = !modsAll)}>{modsAll ? 'Свернуть' : `Ещё ${mods.length - 18}`}</button>
    {/if}
  </div>
</div>

{#if mod}
  <div class="card main">
    <div class="hd">
      <h3>{mod.name}</h3>
      <code class="muted small">{mod.id}</code>
      <span class="grow"></span>
      <div class="search in"><Icon name="search" size={14} /><input class="input" bind:value={find} placeholder="Предмет или настройка" /></div>
    </div>
    <div class="tools">
      <Segmented
        size="sm"
        value={only}
        onchange={(v) => (only = v)}
        options={[{ value: '', label: 'Все', count: items.length }, ...groups.map((x) => ({ value: x.g, label: STAT_GROUPS[x.g], count: x.list.length }))]}
      />
      {#if anyEdited}
        <Segmented
          size="sm"
          value={onlyEdited ? 'ed' : 'all'}
          onchange={(v) => (onlyEdited = v === 'ed')}
          options={[
            { value: 'all', label: 'Все предметы' },
            { value: 'ed', label: 'Изменённые', count: items.filter((i) => edited(i) || patched(i)).length },
          ]}
        />
      {/if}
    </div>
    <p class="small muted pad">
      {#if fromGame}
        Числа — как в подсказке игры (урон и скорость атаки — с базой игрока). Нажми на предмет, чтобы поменять урон, скорость, броню или прочность.
      {:else}
        Без снимка видны только ванильные значения и настройки из конфигов: числа модовых предметов игра считает при запуске. Сними снимок выше — появятся числа и правка.
      {/if}
      {#if drafts}<b class="dr">В черновике правок характеристик: {drafts}.</b>{/if}
    </p>

    {#each shownGroups as { g, list } (g)}
      {@const nEd = list.filter((i) => edited(i)).length}
      <section class="grp">
        <button class="fold" onclick={() => (fold[g] = !fold[g])} aria-expanded={!fold[g]}>
          <Icon name={fold[g] ? 'next' : 'down'} size={14} />
          <span class="lbl">{STAT_GROUPS[g]}</span>
          <span class="muted small">{list.length}{nEd ? ` · в черновике ${nEd}` : ''}</span>
        </button>
        {#if !fold[g]}
          <div class="cards">
            {#each list.slice(0, 300) as i (i.id)}
              {@const keys = keysOf(i)}
              {@const canEdit = !!i.edit && Object.keys(i.edit).length > 0 && snap?.state !== 'unsupported'}
              <button
                class="ic"
                class:ed={edited(i)}
                class:pt={patched(i)}
                disabled={!canEdit}
                onclick={() => (open = i.id)}
                title={canEdit ? 'Открыть и изменить числа' : fromGame ? 'Числа этого предмета не правятся' : 'Числа не правятся без снимка'}
              >
                <span class="ih">
                  <ItemIcon id={i.id} size={32} />
                  <span class="nm"><b>{c.name(i.id)}</b><small>{i.id}</small></span>
                  {#if edited(i)}<em class="tag ac">черновик</em>{:else if patched(i)}<em class="tag warn" title="Патч в игре есть, а в черновике правки нет: «Применить» вернёт исходные числа">патч уберётся</em>{/if}
                </span>
                <span class="kv">
                  {#each keys.slice(0, 4) as k (k)}
                    {@const cm = compare(i, k)}
                    {@const vs = vsText(i.vs[k])}
                    <span class="kl">{statLabel(k)}</span>
                    <span class="vv" class:chg={cm.moved} class:hi={vs.includes('выше')} class:lo={vs.includes('ниже')} title={vs}>
                      {#if cm.moved}<s>{fmtNum(cm.was)}</s>→{/if}<b>{fmtNum(cm.next)}</b>
                    </span>
                  {:else}
                    <span class="kl wide">{fromGame ? 'чисел нет' : 'числа не прочитаны'}</span>
                  {/each}
                </span>
                {#if keys.length > 4}<small class="more">ещё {keys.length - 4}</small>{/if}
              </button>
            {/each}
          </div>
          {#if list.length > 300}<p class="small muted">Ещё {list.length - 300} — уточни поиском.</p>{/if}
        {/if}
      </section>
    {/each}
    {#if !groups.length && !busy}
      <p class="pad small muted">Оружия, брони, инструментов и магии у этого мода не нашлось.</p>
    {:else if !shownGroups.length && !busy}
      <p class="pad small muted">Под фильтр ничего не попало.</p>
    {/if}
    {#if unread && !fromGame}
      <p class="pad small muted">У {unread} из {items.length} предметов числа не прочитаны: мод держит их в коде. Сними снимок — игра покажет их сама.</p>
    {/if}

    <section class="grp">
      <button class="fold" onclick={() => (fold.cfg = !fold.cfg)} aria-expanded={!fold.cfg}>
        <Icon name={fold.cfg ? 'next' : 'down'} size={14} />
        <span class="lbl">Настройки баланса в конфигах</span>
        <span class="muted small">{statSettings.length}</span>
      </button>
      {#if !fold.cfg}
        {#each statSettings as s (s.file + s.key)}
          {@render setting(s)}
        {:else}
          <p class="small muted">{settings.length ? 'Похожих на урон, прочность, ману или перезарядку настроек нет — остальные ниже.' : 'Мод не вынес характеристики в конфиг (или конфиг ещё не создан — он появляется после первого запуска игры).'}</p>
        {/each}
      {/if}
    </section>
    {#if otherSettings.length}
      <section class="grp">
        <button class="fold" onclick={() => (showAll = !showAll)} aria-expanded={showAll}>
          <Icon name={showAll ? 'down' : 'next'} size={14} />
          <span class="lbl">Остальные настройки</span>
          <span class="muted small">{otherSettings.length}</span>
        </button>
        {#if showAll}
          {#each otherSettings.slice(0, 500) as s (s.file + s.key)}
            {@render setting(s)}
          {/each}
        {/if}
      </section>
    {/if}
  </div>
{:else if mods.length}
  <p class="pad muted">Выбери мод выше.</p>
{/if}

{#if opened}
  {@const i = opened}
  {@const keys = keysOf(i)}
  {@const ek = keys.filter((k) => i.edit?.[k])}
  {@const ro = keys.filter((k) => !i.edit?.[k])}
  {@const dp = dps(i)}
  <div class="layer" use:portal>
  <div class="veil" aria-hidden="true" onpointerdown={() => (open = '')}></div>
  <div class="dlg" role="dialog" aria-modal="true" aria-labelledby="st-dlg-t" use:layer={{ close: () => (open = ''), modal: true }}>
    <header>
      <ItemIcon id={i.id} size={48} />
      <div class="nm">
        <h3 id="st-dlg-t">{c.name(i.id)}</h3>
        <small>{i.id} · {STAT_GROUPS[i.group]}{patched(i) ? ' · уже под патчем' : ''}</small>
      </div>
      <span class="grow"></span>
      <button class="ibtn" onclick={() => (open = '')} aria-label="Закрыть" title="Закрыть (Esc)"><Icon name="x" size={18} /></button>
    </header>
    <div class="dbody">
      {#each ek as k (k)}
        {@const s = shown(i, k)}
        {@const cm = compare(i, k)}
        <div class="row" class:chg={cm.moved}>
          <div class="rl">
            <b>{statLabel(k)}</b>
            <small>{i.was?.[k] != null ? (s.next == null ? `в игре ${fmtNum(s.now)} — патч уберётся` : `в игре ${fmtNum(s.now)}, без патча ${fmtNum(i.was[k])}`) : `в игре ${fmtNum(s.now)}`}{vsText(i.vs[k]) ? ` · ${vsText(i.vs[k])}` : ''}</small>
          </div>
          <Stepper
            value={cm.next}
            base={cm.was}
            step={statInt(k) ? (cm.was >= 500 ? 50 : 1) : k === 'speed' ? 0.1 : 0.5}
            int={statInt(k)}
            min={statInt(k) ? 1 : undefined}
            quick
            label={statLabel(k)}
            onchange={(v) => edit(i, k, v)}
          />
          <div class="cmp" aria-live="polite">
            <div class="big">
              <span class="was">{fmtNum(cm.was)}</span>
              <span class="arr" class:up={cm.next > cm.was} class:down={cm.next < cm.was}>→</span>
              <span class="now" class:up={cm.next > cm.was} class:down={cm.next < cm.was}>{fmtNum(cm.next)}</span>
            </div>
            {#if cm.total}
              <small>
                {#if cm.moved && cm.placeWas !== cm.place}{cm.placeWas}-е → <b>{cm.place}-е</b>{:else}<b>{cm.place}-е</b>{/if} из {cm.total} · {groupOf(i.group)}
              </small>
            {:else}
              <small>{cm.moved ? 'изменится после «Применить»' : 'без изменений'}</small>
            {/if}
          </div>
        </div>
      {/each}
      {#if dp}
        <div class="row dps" class:chg={dp.next !== dp.was}>
          <div class="rl"><b>Урон в секунду</b><small>урон × скорость атаки, считается сам</small></div>
          <span></span>
          <div class="cmp">
            <div class="big">
              <span class="was">{fmtNum(dp.was)}</span>
              <span class="arr" class:up={dp.next > dp.was} class:down={dp.next < dp.was}>→</span>
              <span class="now" class:up={dp.next > dp.was} class:down={dp.next < dp.was}>{fmtNum(dp.next)}</span>
            </div>
          </div>
        </div>
      {/if}
      {#if ro.length}
        <div class="ro">
          <span class="lbl">Не правятся</span>
          {#each ro as k (k)}<span class="pill">{statLabel(k)} <b>{fmtNum(i.stats[k])}</b></span>{/each}
        </div>
      {/if}
    </div>
    <footer>
      <p class="small muted">
        {changedKeys(i).length ? `Изменено: ${changedKeys(i).map((k) => statLabel(k).toLowerCase()).join(', ')}. ` : ''}Правка попадёт в черновик. «Применить» запишет патч со снимком «Машины времени» и проверит его новым снимком игры; «Откатить» вернёт файлы побайтно.
      </p>
      <div class="acts">
        <button class="btn sm ghost" onclick={() => reset(i)} disabled={!edited(i) && !patched(i)}><Icon name="undo" size={13} />Вернуть как в игре</button>
        <button class="btn sm" onclick={() => (open = '')}>Готово</button>
      </div>
    </footer>
  </div>
  </div>
{/if}

{#snippet setting(s: StatSetting)}
  <div class="cf" class:warn={s.differs}>
    <div class="nm">
      <b>{s.stat ? `${statLabel(s.stat)}: ` : ''}{humanKey(s.key)}</b>
      <small>{s.file}{keySection(s.key) ? ` · [${keySection(s.key)}]` : ''} · {where(s)}</small>
      {#if s.comment}<small class="cm">{s.comment}</small>{/if}
      {#if s.differs}<small class="df">В разных копиях разное: {s.places.map((p) => `${p.scope === 'world' ? `мир «${p.world}»` : p.scope === 'defaults' ? 'для новых миров' : 'config'} = ${p.raw}`).join(', ')}</small>{/if}
    </div>
    <span class="val">{typeof s.value === 'boolean' ? (s.value ? 'вкл' : 'выкл') : fmtNum(s.value)}</span>
    <span class="muted small rg">{rangeText(s)}</span>
  </div>
{/snippet}

<style>
  .snapbar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 12px;
    padding: 12px 16px;
    margin-bottom: 12px;
  }
  .snapbar.warn {
    border-color: color-mix(in srgb, var(--warn, #d97706) 45%, var(--line));
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .snapbar .grow {
    min-width: 220px;
  }
  .snapbar b {
    display: block;
    font-size: 13px;
  }
  .snapbar small {
    display: block;
    font-size: 12px;
    color: var(--ink-2);
    max-width: 760px;
  }
  .bar {
    height: 3px;
    margin-top: 8px;
    border-radius: 2px;
    background: var(--fill);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    width: 35%;
    background: var(--ac);
    animation: slide 1.4s ease-in-out infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(300%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .bar i {
      animation: none;
      width: 100%;
      opacity: 0.5;
    }
  }
  /* свёртка: заголовок-кнопка */
  .fold {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-width: 0;
    padding: 4px 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .fold:hover .lbl,
  .fold:hover b {
    color: var(--ac);
  }
  .verify {
    margin-bottom: 12px;
    padding: 8px 16px;
  }
  .verify > .fold {
    flex-wrap: wrap;
    color: var(--ok, #16a34a);
  }
  .verify.bad > .fold {
    color: var(--warn, #d97706);
  }
  .verify > .fold b {
    font-size: 13px;
    color: var(--ink);
  }
  .vlist {
    display: grid;
    gap: 2px;
    padding: 6px 0 4px;
  }
  .vr {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto;
    gap: 4px 10px;
    align-items: center;
    padding: 5px 0;
    border-top: 1px solid var(--line);
    font-size: 13px;
  }
  .vr .st {
    font-weight: 700;
    font-size: 12px;
    color: var(--ok, #16a34a);
  }
  .vr.bad .st {
    color: var(--warn, #d97706);
  }
  .vr .why {
    grid-column: 2 / -1;
    color: var(--ink-3);
    margin-top: -4px;
  }
  .mods {
    margin-bottom: 12px;
    padding: 10px 16px 12px;
  }
  .mhd {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink-3);
    min-width: 0;
  }
  .mhd .search {
    flex: 0 1 260px;
  }
  .search .input {
    flex: 1;
    min-width: 0;
    height: 32px;
  }
  .search.in {
    flex: 0 1 260px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    max-height: 168px;
    overflow-y: auto;
  }
  .mchip {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    max-width: 100%;
    height: 32px;
    padding: 0 12px;
    border: 1px solid var(--line);
    border-radius: 99px;
    background: none;
    color: var(--ink-2);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
    align-items: center;
  }
  .mchip b {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .mchip small {
    font-size: 11px;
    color: var(--ink-3);
    white-space: nowrap;
  }
  .mchip:hover {
    border-color: var(--ac);
    color: var(--ink);
  }
  .mchip.on {
    background: var(--ac-soft);
    border-color: var(--ac);
    color: var(--ink);
  }
  .main .hd code {
    font-size: 12px;
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 12px;
    padding: 0 16px 10px;
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    display: block;
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nm small {
    display: block;
    font-size: 11px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nm small.cm {
    white-space: normal;
    color: var(--ink-2);
    max-width: 640px;
  }
  .nm small.df {
    white-space: normal;
    color: var(--warn, var(--ac));
  }
  .pad {
    padding: 0 16px 10px;
    max-width: 760px;
  }
  .dr {
    display: block;
    margin-top: 4px;
    color: var(--ac);
    font-weight: 600;
  }
  .grp {
    border-top: 1px solid var(--line);
    padding: 8px 16px 10px;
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  /* карточки предметов */
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 210px), 1fr));
    gap: 8px;
  }
  .ic {
    display: grid;
    gap: 8px;
    align-content: start;
    min-width: 0;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--bg-1, transparent);
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition:
      border-color 0.15s,
      transform 0.15s;
  }
  .ic:hover:not(:disabled) {
    border-color: var(--ac);
    transform: translateY(-1px);
  }
  .ic:disabled {
    cursor: default;
  }
  .ic.ed {
    border-color: color-mix(in srgb, var(--ac) 60%, var(--line));
    background: color-mix(in srgb, var(--ac) 6%, transparent);
  }
  .ih {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    gap: 8px;
    align-items: center;
  }
  .tag {
    font-style: normal;
    font-size: 10.5px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 6px;
    background: var(--fill);
    color: var(--ink-2);
    white-space: nowrap;
  }
  .tag.warn {
    color: var(--warn, #d97706);
  }
  .tag.ac {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .kv {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 3px 8px;
    font-size: 12px;
  }
  .kl {
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kl.wide {
    grid-column: 1 / -1;
  }
  .vv {
    display: inline-flex;
    gap: 4px;
    align-items: baseline;
    justify-content: flex-end;
    font-variant-numeric: tabular-nums;
    color: var(--ink-3);
  }
  .vv b {
    font-size: 13px;
    color: var(--ink);
  }
  .vv s {
    color: var(--ink-3);
  }
  .vv.chg b {
    color: var(--ac);
  }
  .vv.hi b {
    color: var(--warn, #d97706);
  }
  .more {
    font-size: 11px;
    color: var(--ink-3);
  }
  /* широкая карточка предмета */
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-sheet, 60);
    background: rgba(3, 4, 6, 0.55);
    animation: fadeIn var(--t-el, 0.15s) both;
  }
  .dlg {
    position: fixed;
    z-index: calc(var(--z-sheet, 60) + 1);
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(900px, calc(100vw - 48px));
    max-height: calc(100vh - 48px);
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: 18px;
    background: var(--bg-2);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
    container-type: inline-size;
  }
  .dlg header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 18px 20px 14px;
    border-bottom: 1px solid var(--line);
  }
  .dlg h3 {
    font-size: 18px;
    font-weight: 800;
  }
  .dlg header small {
    display: block;
    font-size: 12px;
    color: var(--ink-3);
  }
  .ibtn {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border: 0;
    border-radius: 9px;
    background: var(--fill);
    color: var(--ink-2);
    cursor: pointer;
  }
  .ibtn:hover {
    color: var(--ink);
  }
  .dbody {
    overflow-y: auto;
    padding: 6px 20px 10px;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(130px, 1fr) minmax(200px, 260px) minmax(180px, 1.1fr);
    gap: 10px 20px;
    align-items: center;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
  }
  .row .rl b {
    font-size: 14px;
  }
  .row .rl small {
    display: block;
    font-size: 12px;
    color: var(--ink-3);
    margin-top: 2px;
  }
  .row :global(.st > .lb) {
    display: none;
  }
  .cmp {
    min-width: 0;
  }
  .big {
    display: flex;
    align-items: baseline;
    gap: 10px;
    font-variant-numeric: tabular-nums;
    font-weight: 800;
  }
  .big .was {
    font-size: 20px;
    color: var(--ink-3);
  }
  .row:not(.chg) .big .was,
  .row:not(.chg) .big .arr {
    display: none;
  }
  .big .arr {
    font-size: 18px;
    color: var(--ink-3);
  }
  .big .now {
    font-size: 28px;
    color: var(--ink);
  }
  .big .up {
    color: var(--warn, #d97706);
  }
  .big .down {
    color: var(--ac);
  }
  .cmp small {
    display: block;
    font-size: 12px;
    color: var(--ink-3);
  }
  .cmp small b {
    color: var(--ink);
  }
  .ro {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 12px 0 4px;
  }
  .pill {
    display: inline-flex;
    gap: 4px;
    padding: 3px 9px;
    border-radius: 99px;
    background: var(--fill);
    font-size: 12px;
    color: var(--ink-2);
  }
  .pill b {
    color: var(--ink);
  }
  .dlg footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
    padding: 12px 20px 16px;
    border-top: 1px solid var(--line);
  }
  .dlg footer p {
    flex: 1 1 320px;
    min-width: 0;
  }
  .acts {
    display: flex;
    gap: 8px;
    margin-left: auto;
  }
  @container (max-width: 640px) {
    .row {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    }
    .row .rl {
      grid-column: 1 / -1;
    }
  }
  .cf {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 120px);
    gap: 12px;
    align-items: start;
    padding: 7px 0;
    border-bottom: 1px solid var(--line);
  }
  .cf:last-child {
    border-bottom: 0;
  }
  .val {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .rg {
    text-align: right;
  }
  @media (max-width: 760px) {
    .search.in,
    .mhd .search {
      flex: 1 1 100%;
    }
    .mhd {
      flex-wrap: wrap;
    }
  }
</style>
