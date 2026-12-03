<script lang="ts">
  import { plural } from '../logic/text';
  // Новый сервер 24/7 прямо из лаунчера (22.11: «чтобы можно было и моды, и сборки»): имя, тариф и что запускаем —
  // ванилла, плагины Paper, сборка из библиотеки (CurseForge, Modrinth или каталог VORDA — друзья получат её же)
  // или свои моды на Fabric/Forge/NeoForge с поиском только совместимых. Проверка — как на сайте (site/lib/hosting/spec.mjs).
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import Dialog from '../workshop/Dialog.svelte';
  import { call, HOST_PLANS, TRIAL_PLAN, type HostCreate, type HostServer, type Instance } from '../bridge';
  import { contentApi, type ContentHit } from '../bridge/content';
  import { app } from '../state/app.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { vords } from '../workshop/catalog';
  import { MOD_CORES, packSpecOf, planFor, type HostPack, type ModCore } from './logic';

  // plan — тариф, выбранный на карточке тарифа во вкладке «Сервер 24/7»
  // trialOk — пробник ещё можно взять (сайт: trial.ok в списке серверов); нет — его карточки в выборе тарифа нет
  let { onclose, oncreated, onshort, plan: startPlan = 'start', trialOk = true }: { onclose: () => void; oncreated: (s: HostServer) => void; onshort: (need: number) => void; plan?: HostCreate['plan']; trialOk?: boolean } = $props();
  const VERSIONS = ['1.21.1', '1.21.4', '1.20.1', '1.20.4', '1.19.2', '1.18.2', '1.16.5', '1.12.2'];
  const KINDS: { id: HostCreate['kind']; icon: IconName; t: string; d: string }[] = [
    { id: 'vanilla', icon: 'cube', t: 'Ванилла', d: 'Чистый Minecraft' },
    { id: 'plugins', icon: 'plug', t: 'Плагины', d: 'Paper: плагины и мини-игры' },
    { id: 'modpack', icon: 'chest', t: 'Сборка', d: 'Твоя сборка из библиотеки' },
    { id: 'custom', icon: 'puzzle', t: 'Моды', d: 'Fabric, Forge или NeoForge' },
  ];
  const CORE_NAME: Record<ModCore, string> = { fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge' };

  let name = $state('Мой сервер');
  let plan = $state<HostCreate['plan']>(untrack(() => startPlan));
  let minecraft = $state('1.21.1');
  let kind = $state<HostCreate['kind']>('vanilla');
  let eula = $state(false);
  // сколько часов сразу в запас (деньги спишутся по часу, когда сервер играет); у пробного — 2 часа бесплатно
  let hours = $state(1);
  const trial = $derived(plan === 'trial');
  $effect(() => {
    if (trial && (kind === 'modpack' || kind === 'custom')) kind = 'vanilla';
  });
  let busy = $state(false);
  const requestId = 'host-' + crypto.randomUUID().replace(/-/g, '').slice(0, 24);

  /* ---------- сборка из библиотеки ---------- */
  type Hostable = { inst: Instance; pack: HostPack; core: ModCore; minecraft: string };
  let hostable = $state<Hostable[] | null>(null);
  let picked = $state<Hostable | null>(null);
  $effect(() => {
    if (kind !== 'modpack' || hostable) return;
    const list = app.library.filter((i) => i.state !== 'installing' && i.loader !== 'Vanilla');
    // 29.11: быстрый паспорт (pack_ref, без отпечатков файлов) и список растёт по мере ответа — раньше окно минутами
    // считало хеши всех модов всех сборок и не давало нажать «Создать».
    hostable = [];
    for (const inst of list) {
      void call('pack_ref', { slug: inst.slug }).catch(() => null).then((id) => {
        const spec = packSpecOf(id);
        if (spec && hostable) hostable = [...hostable, { inst, ...spec }];
      });
    }
  });
  function pickPack(h: Hostable) {
    picked = h;
    minecraft = h.minecraft;
    plan = planFor(h.inst.modCount);
  }

  /* ---------- свои моды ---------- */
  let core = $state<ModCore>('fabric');
  let q = $state('');
  let hits = $state<ContentHit[]>([]);
  let searching = $state(false);
  let mods = $state<{ source: 'modrinth' | 'curseforge'; projectId: string; name: string; icon: string | null }[]>([]);
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (kind !== 'custom') return;
    const text = q.trim(), target = { minecraft, loader: core };
    clearTimeout(timer);
    timer = setTimeout(async () => {
      searching = true;
      try {
        const api = await contentApi();
        const page = await api.search({ kind: 'mod', text: text || undefined, target, onlyCompatible: true, sort: text ? 'relevance' : 'downloads' });
        // на сервере нужны моды с серверной частью: чисто клиентские (миникарта, шейдеры) там бесполезны
        hits = page.items.filter((h) => h.serverSide !== 'unsupported').slice(0, 12);
      } catch {
        hits = [];
      } finally {
        searching = false;
      }
    }, 350);
    return () => clearTimeout(timer);
  });
  const has = (h: ContentHit) => mods.some((m) => h.sources.some((s) => s.id === m.projectId));
  function addMod(h: ContentHit) {
    const s = h.sources.find((x) => x.source === 'modrinth') ?? h.sources[0];
    if (!s || has(h) || mods.length >= 150) return;
    mods = [...mods, { source: s.source, projectId: s.id, name: h.title, icon: h.icon }];
  }

  const ready = $derived(!!name.trim() && eula && (kind !== 'modpack' || !!picked) && (kind !== 'custom' || mods.length > 0));

  async function create(e: Event) {
    e.preventDefault();
    if (!ready || busy) return;
    busy = true;
    const extra: Partial<HostCreate> =
      kind === 'modpack' && picked ? { core: picked.core, pack: picked.pack, items: [] } : kind === 'custom' ? { core, items: mods.map(({ source, projectId, name }) => ({ source, projectId, name })) } : {};
    const r = await call('hosting_create', { name, plan, minecraft, kind, eula: true, requestId, ...(trial ? {} : { hours }), ...extra }).catch((x) => ({ ok: false as const, message: String(x?.message ?? x), code: 'error' as const }));
    busy = false;
    if (r.ok) return oncreated(r.value);
    if (r.code === 'short') return onshort(HOST_PLANS.find((p) => p.id === plan)?.perHour ?? 14);
    toasts.error('Сервер не создался', r.message);
  }
</script>

<Dialog title="Новый сервер 24/7" width={640} {busy} {onclose}>
  <form class="hc" onsubmit={create}>
    <label class="f">
      <span class="muted small">Название</span>
      <input class="input" bind:value={name} maxlength="40" data-autofocus />
    </label>

    <div class="kinds" role="radiogroup" aria-label="Что запускаем">
      {#each KINDS as k (k.id)}
        <button type="button" class="kind fx" class:on={kind === k.id} role="radio" aria-checked={kind === k.id} disabled={trial && (k.id === 'modpack' || k.id === 'custom')} title={trial && (k.id === 'modpack' || k.id === 'custom') ? 'Пробный — для ванилы и лёгких плагинов' : undefined} onclick={() => (kind = k.id)}>
          <span class="ki"><Icon name={k.icon} size={22} /></span>
          <b>{k.t}</b>
          <span>{k.d}</span>
        </button>
      {/each}
    </div>

    {#if kind === 'modpack'}
      <div class="packs">
        {#if hostable === null}
          <p class="muted small">Смотрим, какие сборки можно поставить на сервер…</p>
        {:else if !hostable.length}
          <p class="muted small">Подходящих сборок нет. На сервер ставятся сборки из каталога VORDA, CurseForge и Modrinth на Forge, NeoForge или Fabric. Свою сборку собери на «Моды».</p>
        {:else}
          {#each hostable as h (h.inst.slug)}
            <button type="button" class="pk fx" class:on={picked?.inst.slug === h.inst.slug} onclick={() => pickPack(h)}>
              {#if h.inst.cover}<img src={h.inst.cover} alt="" loading="lazy" />{:else}<span class="ph"><Icon name="chest" size={20} /></span>{/if}
              <span class="pt"><b>{h.inst.name}</b><span class="muted">{CORE_NAME[h.core]} · {h.minecraft}{h.inst.modCount ? ` · ${h.inst.modCount} ${plural(h.inst.modCount, ['мод', 'мода', 'модов'])}` : ''}</span></span>
              {#if picked?.inst.slug === h.inst.slug}<Icon name="check" size={18} />{/if}
            </button>
          {/each}
        {/if}
      </div>
      {#if picked}<p class="muted small">Друзья получат ту же сборку: лаунчер поставит её перед входом. Тариф подобран по числу модов — можно поменять.</p>{/if}
    {/if}

    {#if kind === 'custom'}
      <div class="cores" role="radiogroup" aria-label="Ядро">
        {#each MOD_CORES as c (c)}
          <button type="button" class="chip fx" class:on={core === c} role="radio" aria-checked={core === c} onclick={() => ((core = c), (mods = []))}><Icon name={c} size={16} />{CORE_NAME[c]}</button>
        {/each}
      </div>
    {/if}

    <div class="plans" role="radiogroup" aria-label="Тариф">
      {#if trialOk || trial}
        <button type="button" class="plan fx trial" class:on={trial} role="radio" aria-checked={trial} onclick={() => (plan = 'trial')}>
          <b>{TRIAL_PLAN.name}</b>
          <span>{TRIAL_PLAN.ram} ГБ · до {TRIAL_PLAN.players} игроков</span>
          <span class="pr free">2 часа бесплатно</span>
          <span class="muted fits">один раз — попробовать</span>
        </button>
      {/if}
      {#each HOST_PLANS as p (p.id)}
        <button type="button" class="plan fx" class:on={plan === p.id} role="radio" aria-checked={plan === p.id} onclick={() => (plan = p.id)}>
          <b>{p.name}</b>
          <span>{p.ram} ГБ · до {p.players} игроков</span>
          <span class="pr">{vords(p.perHour)} / ч</span>
          <span class="muted fits">{p.fits}</span>
        </button>
      {/each}
    </div>

    {#if !trial}
      <div class="f">
        <span class="muted small">Сколько часов в запас</span>
        <div class="hrs" role="radiogroup" aria-label="Часы в запас">
          {#each [1, 3, 5, 10, 24] as h (h)}
            <button type="button" class="chip fx" class:on={hours === h} role="radio" aria-checked={hours === h} onclick={() => (hours = h)}>{h} ч</button>
          {/each}
        </div>
        <span class="muted small">Платишь только за часы игры. Спит — не платишь. Неиспользованные часы не сгорают, докупить можно потом.</span>
      </div>
    {/if}

    {#if kind !== 'modpack'}
      <label class="f">
        <span class="muted small">Minecraft</span>
        <select class="input" bind:value={minecraft} onchange={() => (mods = [])}>{#each VERSIONS as v (v)}<option value={v}>{v}</option>{/each}</select>
      </label>
    {/if}

    {#if kind === 'custom'}
      <div class="mods">
        <input class="input" placeholder="Найти мод для сервера — Create, Mekanism, мобы…" bind:value={q} aria-label="Поиск модов" />
        {#if mods.length}
          <div class="chosen" aria-label="Моды сервера">
            {#each mods as m (m.projectId)}
              <span class="tag">{#if m.icon}<img src={m.icon} alt="" />{/if}{m.name}<button type="button" aria-label="Убрать {m.name}" onclick={() => (mods = mods.filter((x) => x !== m))}><Icon name="x" size={12} /></button></span>
            {/each}
          </div>
        {/if}
        <div class="hits" aria-busy={searching}>
          {#each hits as h (h.key)}
            <button type="button" class="hit fx" disabled={has(h)} onclick={() => addMod(h)}>
              {#if h.icon}<img src={h.icon} alt="" loading="lazy" />{:else}<span class="ph"><Icon name="puzzle" size={16} /></span>{/if}
              <span class="pt"><b>{h.title}</b><span class="muted">{h.summaryRu ?? h.summary}</span></span>
              <Icon name={has(h) ? 'check' : 'plus'} size={16} />
            </button>
          {:else}
            <p class="muted small">{searching ? 'Ищем…' : `Ничего не нашлось под ${CORE_NAME[core]} ${minecraft}.`}</p>
          {/each}
        </div>
        <p class="muted small">Показываем только моды под {CORE_NAME[core]} {minecraft}, у которых есть серверная часть. Зависимости сервер доставит сам. Друзьям нужны те же моды — собери им сборку в «Собрать свою».</p>
      </div>
    {/if}

    <label class="eula">
      <input type="checkbox" bind:checked={eula} />
      <span>Принимаю <button type="button" class="link" onclick={() => call('open_url', { url: 'https://aka.ms/MinecraftEULA' })}>лицензионное соглашение Minecraft (EULA)</button></span>
    </label>
    <!-- пробник бесплатный: фраза про ворды и «час игры на балансе» рядом с ним путала (QA 28.11) -->
    {#if trial}
      <p class="muted small">Пробный — 2 часа бесплатно, ворды не нужны. Время кончится — сервер уснёт и сохранит мир, продлить можно за ворды.</p>
    {:else}
      <p class="muted small">Ворды списываются поминутно, только пока Minecraft в сети. Для создания на балансе нужен час игры.</p>
    {/if}
    <div class="act">
      <span class="sp"></span>
      <button class="btn primary fx" disabled={!ready || busy}><Icon name="cloud" size={18} />{busy ? 'Создаём…' : 'Создать сервер'}</button>
    </div>
  </form>
</Dialog>

<style>
  .hc {
    display: grid;
    gap: 14px;
    margin-top: 12px;
  }
  .f {
    display: grid;
    gap: 4px;
  }
  .small {
    font-size: 12.5px;
  }
  .kinds {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }
  .kind {
    display: grid;
    gap: 4px;
    justify-items: start;
    padding: 12px;
    text-align: left;
    border-radius: var(--r2);
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line);
    font-size: 12px;
    color: var(--ink-3);
  }
  .kind b {
    font-size: 14px;
    color: var(--ink);
  }
  .ki {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.05);
  }
  .kind.on {
    box-shadow: inset 0 0 0 2px var(--ac);
    background: var(--ac-soft);
  }
  .packs,
  .hits {
    display: grid;
    gap: 6px;
    max-height: 240px;
    overflow: auto;
    padding-right: 2px;
  }
  .pk,
  .hit {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: var(--r1);
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line);
    text-align: left;
  }
  .pk.on {
    box-shadow: inset 0 0 0 2px var(--ac);
    background: var(--ac-soft);
  }
  .hit:disabled {
    opacity: 0.55;
  }
  .pk img,
  .hit img,
  .ph {
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 10px;
    object-fit: cover;
  }
  .hit img,
  .hit .ph {
    width: 32px;
    height: 32px;
    border-radius: 8px;
  }
  .ph {
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.05);
  }
  .pt {
    flex: 1;
    display: grid;
    min-width: 0;
    font-size: 12px;
  }
  .pt b {
    font-size: 13.5px;
  }
  .pt span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cores {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .cores .chip {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .mods {
    display: grid;
    gap: 8px;
  }
  .chosen {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chosen .tag {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .chosen img {
    width: 16px;
    height: 16px;
    border-radius: 4px;
  }
  .plans {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }
  .plan {
    display: grid;
    gap: 3px;
    padding: 12px;
    text-align: left;
    border-radius: var(--r1);
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line);
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .plan b {
    font-size: 15px;
    color: var(--ink);
  }
  .plan.on {
    box-shadow: inset 0 0 0 2px var(--ac);
    background: var(--ac-soft);
  }
  .pr {
    font-weight: 700;
    color: var(--ink);
  }
  .pr.free {
    color: var(--ok);
  }
  .plan.trial {
    background: linear-gradient(160deg, rgba(46, 211, 167, 0.1), var(--fill));
  }
  .hrs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .kind:disabled {
    opacity: 0.45;
  }
  .fits {
    font-size: 11.5px;
  }
  select.input {
    height: 40px;
    color: var(--ink);
  }
  select option {
    background: var(--bg-3);
  }
  .eula {
    display: flex;
    gap: 10px;
    align-items: center;
    font-size: 13.5px;
  }
  .eula input {
    width: 18px;
    height: 18px;
    accent-color: var(--ac);
  }
  .link {
    color: var(--ac);
    text-decoration: underline;
  }
  .act {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .sp {
    flex: 1;
  }
  @media (max-width: 720px) {
    .kinds,
    .plans {
      grid-template-columns: repeat(2, 1fr);
    }
  }
</style>
