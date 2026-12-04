<script lang="ts">
  // Вкладка «Скины» Мастерской: витрина готовых образов VORDA Skin+, конструктор (тело, причёска, лицо и выражение,
  // аксессуары, цвета), примерка на манекене с танцем гибкого рига, «Надеть» и покупка через общее окно Мастерской.
  // Классические PNG-скины — третьим разделом (их сетку передаёт Workshop). Данные — public/skinplus (каталог мода).
  import type { Snippet } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  // WebGL2-манекен со слоем Skin+ (cosmetics-hd); без WebGL2 — CSS-манекен без анимации
  import GlMannequin from '../workshop/gl/GlMannequin.svelte';
  import { RARITY, type Rarity } from '../workshop/catalog';
  import { isFlexClip } from '../workshop/flex';
  import type { Clip } from '../workshop/clip';
  import type { SkinPlusView } from './SkinPlusLayer.svelte';
  import { budget, colorsOf, EMPTY, fromLook, items as skinItems, keyOf, loadCatalog, loadSaved, MAX_ACC, recolorSkin, save, skinTone, toBuy, type Catalog, type Role, type Selection } from './skinplus';

  let {
    owned,
    clips = {},
    names = {},
    baseSkin,
    baseSlim = false,
    shopOpen = true,
    plus = false,
    onplus = () => {},
    onwear,
    classic,
  }: {
    /** ключи купленного (skin:plus-…) */
    owned: Set<string>;
    clips?: Record<string, Clip>;
    /** русские названия танцев (id → имя из каталога Мастерской) */
    names?: Record<string, string>;
    /** текущий скин игрока — основа конструктора, если образ не выбран */
    baseSkin: string;
    baseSlim?: boolean;
    shopOpen?: boolean;
    /** активна ли VORDA+: Skin+ входит в подписку и отдельно не продаётся (owned уже со всем Skin+) */
    plus?: boolean;
    /** открыть экран VORDA+ */
    onplus?: () => void;
    /** надеть: текстура 64×64 (dataURL), узкие руки, выбор Skin+ */
    onwear: (skin: string, slim: boolean, sel: Selection) => void;
    /** сетка классических PNG-скинов (из Workshop) */
    classic?: Snippet;
  } = $props();

  let cat = $state.raw<Catalog | null>(null);
  let failed = $state(false);
  void loadCatalog().then((c) => (cat = c)).catch(() => (failed = true));

  type Sec = 'looks' | 'make' | 'classic';
  let sec = $state<Sec>('looks');
  type Part = 'body' | 'hair' | 'face' | 'acc' | 'colors';
  let part = $state<Part>('hair');
  let sel = $state<Selection>(loadSaved() ?? { ...EMPTY });
  let styleF = $state<string | null>(null);

  const all = $derived(cat ? skinItems(cat) : []);
  const byKey = $derived(new Map(all.map((i) => [i.key, i])));
  const has = (id: string) => owned.has(keyOf(id)) || (byKey.get(keyOf(id))?.price ?? 0) === 0;

  /* ---------- текстура примерки ---------- */
  const lookSkin = $derived(cat && sel.look ? `/skinplus/${cat.looks[sel.look].skin}` : baseSkin);
  const body = $derived(cat?.bodies[sel.body]);
  const slim = $derived(body?.slim ?? (cat && sel.look ? cat.looks[sel.look].slim : baseSlim));
  let tex = $state('');
  let tone = $state<number | null>(null);
  let skinData = $state('');
  $effect(() => {
    const url = lookSkin;
    // свой цвет кожи — перекраска кожи всего скина (recolorSkin), а не только век на лице
    const skinCol = sel.colors.skin;
    let alive = true;
    const img = new Image();
    img.onload = () => {
      if (!alive) return;
      const c = document.createElement('canvas');
      c.width = c.height = 64;
      const x = c.getContext('2d', { willReadFrequently: true });
      if (!x) return;
      x.drawImage(img, 0, 0);
      const d = x.getImageData(0, 0, 64, 64);
      tone = skinTone(d.data);
      if (skinCol && tone !== null && recolorSkin(d.data, tone, parseInt(skinCol.slice(1), 16))) x.putImageData(d, 0, 0);
      skinData = c.toDataURL('image/png');
      // склейка слоёв для формы тела (как SkinPlus.composite): непрозрачный второй слой поверх первого
      const pairs = [[0, 0, 32, 0, 32, 16], [16, 16, 16, 32, 24, 16], [40, 16, 40, 32, 16, 16], [32, 48, 48, 48, 16, 16], [0, 16, 0, 32, 16, 16], [16, 48, 0, 48, 16, 16]];
      for (const [bu, bv, ou, ov, w, h] of pairs) {
        const over = x.getImageData(ou, ov, w, h), base = x.getImageData(bu, bv, w, h);
        for (let k = 0; k < over.data.length; k += 4) if (over.data[k + 3] > 127) base.data.set([over.data[k], over.data[k + 1], over.data[k + 2], 255], k);
        x.putImageData(base, bu, bv);
      }
      tex = c.toDataURL('image/png');
    };
    img.src = url;
    return () => (alive = false);
  });

  // выбор конструктора сохраняется сразу (цвета, лицо, выражение…), а не только по «Надеть»: после перезапуска — тот же
  $effect(() => {
    const snap = $state.snapshot(sel) as Selection;
    const id = setTimeout(() => save(snap), 300);
    return () => clearTimeout(id);
  });

  /* ---------- танец ---------- */
  const dances = $derived(Object.entries(clips).filter(([, c]) => isFlexClip(c)).map(([id]) => id).slice(0, 12));
  let dance = $state<string | null>(null);
  let yaw = $state(-24);
  const colors = $derived(cat ? colorsOf(sel, cat) : {});
  const view = $derived<SkinPlusView | null>(cat && tex ? { cat, sel, colors, tex, slim, skinTone: sel.colors.skin ? parseInt(sel.colors.skin.slice(1), 16) : tone, moving: !!dance, seed: 7 } : null);

  /* ---------- выбор ---------- */
  function takeLook(id: string) {
    if (!cat) return;
    sel = fromLook(cat, id);
  }
  /** Правка части отвязывает выбор от готового образа (кроме цвета и выражения). */
  function edit(p: Partial<Selection>) {
    const keepLook = Object.keys(p).every((k) => k === 'colors' || k === 'expr');
    sel = { ...sel, ...p, look: keepLook ? sel.look : undefined };
  }
  const SLOT_ONE = (a: string) => cat?.acc[a]?.slot ?? a;
  function toggleAcc(id: string) {
    if (sel.acc.includes(id)) return edit({ acc: sel.acc.filter((a) => a !== id) });
    // один аксессуар на место: два «на голову» заменяют друг друга
    const rest = sel.acc.filter((a) => SLOT_ONE(a) !== SLOT_ONE(id));
    if (rest.length >= MAX_ACC) return;
    edit({ acc: [...rest, id] });
  }
  const B = $derived(cat ? budget(cat, sel) : { voxels: 0, pieces: 0, ok: true });
  // чего нет у игрока: без VORDA+ — кнопка «Входит в VORDA+» вместо покупки за ворды
  const need = $derived(cat ? toBuy(cat, sel, owned) : []);

  const PALETTE: Record<Role, string[]> = {
    hair: ['#1d1b24', '#3a2418', '#6b4430', '#8a3b22', '#b5562b', '#d29a4a', '#e0c070', '#e8dcc0', '#d9c8ff', '#ff7ab6', '#2fb3a6', '#5a7cff'],
    eyes: ['#3f8fd8', '#4caf50', '#6a4a2a', '#9a6bff', '#c07a2a', '#39ffd5', '#7fd8f5', '#e04a5a'],
    accent: ['#39ffd5', '#47d6ff', '#ff5a8a', '#ffd65a', '#56d17a', '#d8484f', '#b98cff', '#2b2d6e'],
    skin: ['#f1c7a5', '#e6b48e', '#d8a383', '#c99a6e', '#b57a55', '#8f5b3c', '#7a4b32', '#5a3624'],
  };
  const ROLE_NAME: Record<Role, string> = { hair: 'Волосы и брови', eyes: 'Глаза', accent: 'Акцент: заколки, подсветка, ткань', skin: 'Тон кожи' };
  const styles = $derived(cat ? [...new Set(Object.values(cat.looks).map((l) => l.style))] : []);
  const looks = $derived(cat ? Object.entries(cat.looks).filter(([, l]) => !styleF || l.style === styleF) : []);

  function wearNow() {
    if (!cat || !skinData) return;
    save(sel);
    onwear(skinData, slim, $state.snapshot(sel) as Selection);
  }
  // миниатюры Skin+ из мода: 120 px — «пиксельно» (без мыла при растяжении), 240 px и больше — гладкое уменьшение
  const hiRes = (e: Event) => {
    const im = e.currentTarget as HTMLImageElement;
    if (im.naturalWidth >= 240) im.classList.add('hi');
  };
  const price = (id: string, p: number) => (has(id) ? (p === 0 ? 'бесплатно' : plus ? 'в VORDA+' : 'твоё') : null);
</script>

<div class="sk">
  {#if failed}
    <p class="muted empty">Каталог объёмных скинов не загрузился. Классические скины — ниже.</p>
  {/if}

  <!-- ===== примерка ===== -->
  <div class="try">
    <div class="st" role="img" aria-label="Примерка образа">
      <div class="fig">
        {#if view}
          <GlMannequin skin={skinData || lookSkin} {slim} px={8} {yaw} still={!dance} clip={dance ? (clips[dance] ?? null) : null} skinplus={view} label="Примерка образа VORDA Skin+" />
        {:else}
          <div class="skel"></div>
        {/if}
      </div>
      <div class="tools">
        <button class="ibtn fx" aria-label="Повернуть влево" title="Повернуть влево" onclick={() => (yaw -= 45)}><Icon name="back" size={16} /></button>
        <button class="ibtn fx" aria-label="Повернуть вправо" title="Повернуть вправо" onclick={() => (yaw += 45)}><Icon name="next" size={16} /></button>
      </div>
    </div>
    <div class="side">
      {#if cat}
        {@const l = sel.look ? cat.looks[sel.look] : null}
        <b class="ttl">{l ? l.name : 'Свой образ'}</b>
        {#if l}<span class="rc" style:--rc={RARITY[l.rarity].color}>{RARITY[l.rarity].name} · {l.style}</span><span class="muted small">{l.about}</span>{/if}
        <div class="row">
          <span class="lbl">Танец</span>
          <select class="input sm" bind:value={dance} aria-label="Танец для примерки">
            <option value={null}>Покой</option>
            {#each dances as d (d)}<option value={d}>{names[d] ?? d.replace(/^orig-/, '').replace(/-/g, ' ')}</option>{/each}
          </select>
        </div>
        {#if sel.face && cat.faces[sel.face]}
          <div class="chips" role="radiogroup" aria-label="Выражение лица">
            {#each cat.faces[sel.face].expressions as e (e.id)}
              <button class="chip sm" role="radio" aria-checked={sel.expr === e.id} class:on={sel.expr === e.id} onclick={() => edit({ expr: e.id })}>{e.name}</button>
            {/each}
          </div>
        {/if}
        <span class="muted small" title="Пределы формата VORDA Skin+">Детали {B.pieces}/{cat.limits.pieces} · вокселей {B.voxels.toLocaleString('ru-RU')}/{cat.limits.voxels.toLocaleString('ru-RU')}</span>
        <div class="acts">
          {#if need.length && !plus && shopOpen}
            <button class="btn primary fx vplus" onclick={onplus}><Icon name="crown" size={16} />Входит в VORDA+</button>
            <button class="btn glass fx" onclick={wearNow} title="Примерка видна только тебе, пока нет VORDA+">Примерить</button>
          {:else}
            <button class="btn primary fx" disabled={!B.ok || !skinData} onclick={wearNow}><Icon name="check" size={16} />Надеть</button>
          {/if}
        </div>
        <span class="muted small">В игре объёмный скин видят друзья с VORDA Nexus; без мода — обычный скин 64×64.</span>
      {/if}
    </div>
  </div>

  <nav class="segs" aria-label="Разделы скинов">
    {#each [['looks', 'Образы'], ['make', 'Конструктор'], ['classic', 'Классические']] as [id, label] (id)}
      <button class="seg" class:on={sec === id} aria-pressed={sec === id} onclick={() => (sec = id as Sec)}>{label}</button>
    {/each}
  </nav>

  {#if sec === 'looks' && cat}
    <div class="chips">
      <button class="chip" class:on={!styleF} onclick={() => (styleF = null)}>Все</button>
      {#each styles as s (s)}<button class="chip" class:on={styleF === s} onclick={() => (styleF = styleF === s ? null : s)}>{s}</button>{/each}
    </div>
    <div class="grid">
      {#each looks as [id, l] (id)}
        <button class="card fx" class:on={sel.look === id} style:--rc={RARITY[l.rarity].color} onclick={() => takeLook(id)} aria-pressed={sel.look === id}>
          <img src="/skinplus/thumbs/{id}.png" alt="" loading="lazy" decoding="async" onload={hiRes} />
          <b>{l.name}</b>
          <span class="meta"><span class="rc">{RARITY[l.rarity].name}</span>{#if price(id, l.price)}<span class="ok">{price(id, l.price)}</span>{:else}<span class="pr vp" title="Входит в VORDA+">V+</span>{/if}</span>
        </button>
      {/each}
    </div>
  {:else if sec === 'make' && cat}
    <div class="chips" role="tablist" aria-label="Конструктор">
      {#each [['body', 'Тело'], ['hair', 'Причёска'], ['face', 'Лицо'], ['acc', 'Аксессуары'], ['colors', 'Цвета']] as [id, label] (id)}
        <button class="chip" role="tab" aria-selected={part === id} class:on={part === id} onclick={() => (part = id as Part)}>{label}</button>
      {/each}
    </div>
    {#if part === 'body'}
      <div class="grid">
        {#each Object.entries(cat.bodies) as [id, b] (id)}
          <button class="card fx" class:on={sel.body === id} onclick={() => edit({ body: id })} aria-pressed={sel.body === id}>
            <img class="tall" src="/skinplus/thumbs/body-{id}.png" alt="" loading="lazy" decoding="async" onload={hiRes} />
            <b>{b.name}</b><span class="muted small">{b.about}</span>
          </button>
        {/each}
      </div>
    {:else if part === 'hair' || part === 'face'}
      {@const src: Record<string, { name: string; rarity: Rarity; price: number }> = part === 'hair' ? cat.hair : cat.faces}
      <div class="grid sm">
        {#if part === 'hair'}<button class="card fx" class:on={!sel.hair} onclick={() => edit({ hair: null })}><span class="none"><Icon name="x" size={22} /></span><b>Без объёма</b><span class="muted small">волосы со скина</span></button>{/if}
        {#each Object.entries(src) as [id, d] (id)}
          {@const on = part === 'hair' ? sel.hair === id : sel.face === id}
          <button class="card fx" class:on style:--rc={RARITY[d.rarity].color} aria-pressed={on} onclick={() => edit(part === 'hair' ? { hair: id } : { face: id })}>
            <img src="/skinplus/thumbs/{id}.png" alt="" loading="lazy" decoding="async" onload={hiRes} />
            <b>{d.name}</b>
            <span class="meta"><span class="rc">{RARITY[d.rarity].name}</span>{#if price(id, d.price)}<span class="ok">{price(id, d.price)}</span>{:else}<span class="pr vp" title="Входит в VORDA+">V+</span>{/if}</span>
          </button>
        {/each}
      </div>
    {:else if part === 'acc'}
      <p class="muted small">До {MAX_ACC} аксессуаров, по одному на место (голова, лицо, шея, рука, пояс).</p>
      <div class="grid sm">
        {#each Object.entries(cat.acc) as [id, d] (id)}
          {@const on = sel.acc.includes(id)}
          <button class="card fx" class:on style:--rc={RARITY[d.rarity].color} aria-pressed={on} onclick={() => toggleAcc(id)}>
            <img src="/skinplus/thumbs/{id}.png" alt="" loading="lazy" decoding="async" onload={hiRes} />
            <b>{d.name}</b>
            <span class="meta"><span class="rc">{RARITY[d.rarity].name}</span>{#if price(id, d.price)}<span class="ok">{price(id, d.price)}</span>{:else}<span class="pr vp" title="Входит в VORDA+">V+</span>{/if}</span>
          </button>
        {/each}
      </div>
    {:else}
      <div class="colors">
        {#each Object.keys(PALETTE) as r (r)}
          {@const role = r as Role}
          <div class="crow">
            <span class="lbl">{ROLE_NAME[role]}</span>
            <div class="sw">
              {#each PALETTE[role] as c (c)}
                <button class="dot" class:on={colors[role] === c} style:background={c} aria-label="{ROLE_NAME[role]}: {c}" aria-pressed={colors[role] === c} onclick={() => edit({ colors: { ...sel.colors, [role]: c } })}></button>
              {/each}
              <input type="color" class="pick" value={colors[role] ?? '#888888'} aria-label="{ROLE_NAME[role]}: свой цвет" oninput={(e) => edit({ colors: { ...sel.colors, [role]: e.currentTarget.value } })} />
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {:else if sec === 'classic'}
    {@render classic?.()}
  {/if}
</div>

<style>
  .sk {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    grid-column: 1 / -1;
  }
  .try {
    display: grid;
    grid-template-columns: minmax(180px, 220px) 1fr;
    gap: 14px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .st {
    position: relative;
    height: 320px;
    border-radius: var(--r1);
    background: radial-gradient(120% 80% at 50% 90%, var(--fill-2), transparent);
    overflow: hidden;
  }
  .fig {
    position: absolute;
    left: 50%;
    top: 40px;
    transform: translateX(-50%);
  }
  .tools {
    position: absolute;
    right: 6px;
    bottom: 6px;
    display: flex;
    gap: 4px;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .ttl {
    font-size: 17px;
  }
  .rc {
    color: var(--rc);
    font-size: 12px;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .lbl {
    font-size: 12px;
    color: var(--ink-3);
  }
  .acts {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    margin-top: auto;
  }
  .segs {
    display: flex;
    gap: 4px;
  }
  .seg {
    padding: 6px 14px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: transparent;
    color: var(--ink-2);
    cursor: pointer;
  }
  .seg.on {
    background: var(--ac);
    color: var(--ac-ink);
    border-color: transparent;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 10px;
  }
  .grid.sm {
    grid-template-columns: repeat(auto-fill, minmax(118px, 1fr));
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 3px;
    align-items: flex-start;
    padding: 8px;
    border-radius: var(--r2);
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    text-align: left;
    cursor: pointer;
    box-shadow: inset 0 -2px 0 color-mix(in srgb, var(--rc, transparent) 55%, transparent);
  }
  .card:hover {
    background: var(--fill-2);
  }
  .card.on {
    border-color: var(--ac);
    box-shadow: 0 0 0 1px var(--ac), inset 0 -2px 0 var(--rc, var(--ac));
  }
  .card img:global(.hi) {
    image-rendering: auto;
  }
  /* у миниатюр тел макушка у самого края картинки — немного воздуха сверху */
  .card img.tall {
    padding-top: 8%;
    box-sizing: border-box;
  }
  .card img,
  .none {
    width: 100%;
    aspect-ratio: 1;
    object-fit: contain;
    image-rendering: pixelated;
    display: grid;
    place-items: center;
  }
  .card b {
    font-size: 13px;
  }
  .meta {
    display: flex;
    gap: 8px;
    font-size: 12px;
    width: 100%;
    justify-content: space-between;
  }
  .pr {
    display: inline-flex;
    gap: 3px;
    align-items: center;
    font-family: var(--f-mono);
  }
  .ok {
    color: var(--ok);
  }
  /* часть VORDA+: золотая метка вместо цены */
  .vp {
    padding: 0 5px;
    border-radius: 6px;
    font-weight: 800;
    color: #1a1305;
    background: linear-gradient(135deg, #ffd66b, #f2a93b);
  }
  .vplus {
    background: linear-gradient(135deg, #ffd66b, #f2a93b);
    color: #1a1305;
  }
  .small {
    font-size: 12px;
  }
  .colors {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .crow {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .sw {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .dot {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 2px solid var(--line);
    cursor: pointer;
  }
  .dot.on {
    border-color: var(--ac);
    box-shadow: 0 0 0 2px var(--ac);
  }
  .pick {
    width: 32px;
    height: 28px;
    border: none;
    background: none;
    cursor: pointer;
  }
  .skel {
    width: 128px;
    height: 256px;
    border-radius: var(--r2);
    background: var(--fill-2);
  }
  .empty {
    padding: 8px 2px;
  }
  @media (max-width: 720px) {
    .try {
      grid-template-columns: 1fr;
    }
  }
</style>
