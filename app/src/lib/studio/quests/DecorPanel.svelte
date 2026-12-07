<!-- Оформление книги: готовые наборы в один клик, картинки на холсте главы (свой PNG, пиксель-арт Студии, текстура
     предмета), формы квестов и линии, фон и цвета темы FTB Quests. Всё пиксель-арт, нарисованный кодом, — без ИИ-картинок. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { iconOf, texId, wantIcons } from './api';
  import { THEME_DEFAULTS, PRESETS, badgeSpot, bgValue, imagesOf, isDeco, newImage, parseBg, rgbOf, argb, scatter, themeValue, withAlpha, type Preset } from './decor';
  import ItemPicker from './ItemPicker.svelte';
  import { questName } from './logic';
  import { pickPng, putPicture } from './picture';
  import { SPRITES, TILES, badge, dataUrl, png, versionOf } from './pixel';
  import type { Reg } from './registry';
  import { SHAPE_NAMES, SHAPES, type Book, type ChapterImage, type ModInfo } from './types';

  let {
    slug,
    book = $bindable(),
    chIndex,
    theme = $bindable(),
    imageSel = $bindable(),
    place,
    names,
    reg,
    mods,
    readOnly = false,
  }: {
    slug: string;
    book: Book;
    chIndex: number;
    theme: Record<string, string>;
    imageSel: number | null;
    place: string;
    names: Record<string, string>;
    reg: Reg | null;
    mods: ModInfo[];
    readOnly?: boolean;
  } = $props();

  let busy = $state('');
  let error = $state('');
  let everywhere = $state(true);
  let withBadge = $state(true);
  let sprites = $state(false);
  let itemPick = $state(false);

  const chapter = $derived(book.chapters[chIndex]);
  const imgs = $derived(imagesOf(chapter));
  const sel = $derived(imageSel !== null ? imgs[imageSel] : undefined);
  const version = $derived(versionOf(book.title));
  const decoCount = $derived(book.chapters.reduce((a, c) => a + imagesOf(c).filter(isDeco).length, 0));
  const themed = $derived(Object.values(theme).some(Boolean));
  const bg = $derived(parseBg(themeValue(theme, 'background')));

  // превью пиксель-арта (рисуется кодом один раз)
  const spritePng = new Map(SPRITES.map((s) => [s.id, png(s.draw())]));
  const tilePng = new Map(TILES.map((t) => [t.id, png(t.draw())]));
  const spriteUrl = new Map([...spritePng].map(([k, v]) => [k, dataUrl(v)]));
  const tileUrl = new Map([...tilePng].map(([k, v]) => [k, dataUrl(v)]));

  let tick = $state(0);
  const tex = (p: string) => {
    void tick;
    return p ? iconOf(texId(p)) : null;
  };
  $effect(() => {
    wantIcons(slug, [...imgs.map((i) => i.image), bg.texture].filter(Boolean).map(texId), () => tick++);
  });

  async function run(what: string, f: () => Promise<void>) {
    busy = what;
    error = '';
    try {
      await f();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = '';
    }
  }

  function setImages(list: ChapterImage[], select: number | null = imageSel) {
    book.chapters[chIndex].images = list;
    imageSel = select;
  }

  /** Центр квестов главы — куда ставить новую картинку. */
  function center(): { x: number; y: number } {
    const qs = chapter.quests;
    if (!qs.length) return { x: 0, y: 0 };
    const xs = qs.map((q) => q.x);
    const ys = qs.map((q) => q.y);
    return { x: Math.round(((Math.min(...xs) + Math.max(...xs)) / 2) * 2) / 2, y: Math.round(((Math.min(...ys) + Math.max(...ys)) / 2) * 2) / 2 };
  }

  function add(im: ChapterImage) {
    setImages([...imgs, im], imgs.length);
  }

  const uploadSprite = async (id: string) => (await putPicture(slug, `deco_${id}`, spritePng.get(id)!, 'image')).texture;

  // ---- добавить картинку

  const addOwn = (logo: boolean) =>
    run('own', async () => {
      const bytes = await pickPng();
      if (!bytes) return;
      const { texture, w, h } = await putPicture(slug, logo ? `logo_${book.title || 'pack'}` : 'picture', bytes, 'image');
      if (logo) {
        // логотип над квестами: шириной в 6 клеток (или меньше, если узкий)
        const width = Math.min(8, Math.max(2, 6 * Math.min(1, w / h / 2)));
        const height = Math.round((width * h) / w * 100) / 100;
        const s = badgeSpot(chapter.quests);
        const c = center();
        add({ ...newImage(texture, c.x, s.y - height / 2, Math.round(width * 100) / 100, height), hover: book.title ? [book.title] : [], order: 5 });
      } else {
        const c = center();
        const k = Math.max(w, h);
        add(newImage(texture, c.x, c.y, Math.round((w / k) * 2 * 100) / 100, Math.round((h / k) * 2 * 100) / 100));
      }
    });

  const addSprite = (id: string) =>
    run('sprite', async () => {
      const t = await uploadSprite(id);
      const c = center();
      const sp = SPRITES.find((s) => s.id === id)!.draw();
      add(newImage(t, c.x, c.y, sp.w >= sp.h ? 1 : sp.w / sp.h, sp.h > sp.w ? 1 : sp.h / sp.w));
      sprites = false;
    });

  const addBadge = () =>
    run('badge', async () => {
      const b = badge(`v${version || '1.0'}`);
      const { texture } = await putPicture(slug, `deco_badge_${version || '1_0'}`, png(b), 'image');
      const s = badgeSpot(chapter.quests);
      add({ ...newImage(texture, s.x, s.y, Math.round((0.8 * b.w) / b.h * 100) / 100, 0.8), hover: [`Версия ${version || '1.0'}`], order: 5 });
    });

  /** Плоская текстура предмета: `ns:item/x`, иначе `ns:block/x` (как в книгах авторов, например Edenium). */
  const addItem = (id: string) =>
    run('item', async () => {
      itemPick = false;
      const [ns, p] = id.split(':');
      for (const path of [`${ns}:item/${p}`, `${ns}:block/${p}`]) {
        const got = await new Promise<string | null | undefined>((r) => {
          wantIcons(slug, [texId(path)], () => r(iconOf(texId(path))));
          const now = iconOf(texId(path));
          if (now !== undefined) r(now);
        });
        if (got) {
          const c = center();
          add(newImage(path, c.x, c.y));
          return;
        }
      }
      throw new Error(`У «${names[id] ?? id}» нет плоской текстуры (модель из блоков) — возьми другой предмет или свой PNG.`);
    });

  // ---- правка выбранной

  function patch(p: Partial<ChapterImage>) {
    if (imageSel === null) return;
    Object.assign(book.chapters[chIndex].images![imageSel], p);
  }
  function remove() {
    if (imageSel === null) return;
    setImages(imgs.filter((_, i) => i !== imageSel), null);
  }
  function duplicate() {
    if (!sel) return;
    add({ ...$state.snapshot(sel), k: -1, x: sel.x + 0.5, y: sel.y + 0.5, hover: [...sel.hover] });
  }
  function layer(d: number) {
    if (!sel) return;
    patch({ order: Math.max(-1000, Math.min(1000, sel.order + d)) });
  }
  const num = (v: string, lo: number, hi: number, def: number) => {
    const n = parseFloat(v.replace(',', '.'));
    return Number.isFinite(n) ? Math.max(lo, Math.min(hi, n)) : def;
  };
  const colorHex = (c: number) => `#${(c & 0xffffff).toString(16).padStart(6, '0')}`;

  // ---- наборы

  const applyPreset = (p: Preset) =>
    run(`preset:${p.id}`, async () => {
      const tile = TILES.find((t) => t.id === p.tile)!;
      const bgTex = (await putPicture(slug, tile.id, tilePng.get(tile.id)!, 'tile')).texture;
      const deco = new Map<string, string>();
      for (const id of new Set(p.decor)) deco.set(id, await uploadSprite(id));
      theme = {
        ...theme,
        background: bgValue({ texture: bgTex, color: '#F0FFFFFF', tile: 32 }),
        dependency_line_completed_color: p.lineDone,
        dependency_line_uncompleted_color: p.lineTodo,
        quest_not_started_color: p.outline,
      };
      book.defaultShape = p.shape;
      const targets = everywhere ? book.chapters.map((_, i) => i) : [chIndex];
      let badgeTex = '';
      let badgeW = 0;
      if (withBadge && version) {
        const b = badge(`v${version}`);
        badgeTex = (await putPicture(slug, `deco_badge_${version}`, png(b), 'image')).texture;
        badgeW = Math.round((0.8 * b.w) / b.h * 100) / 100;
      }
      const first = [...book.chapters].sort((a, b) => a.order - b.order)[0]?.id;
      for (const ci of targets) {
        const c = book.chapters[ci];
        const keep = imagesOf(c).filter((i) => !isDeco(i));
        const spots = scatter(c.quests, Math.round(c.quests.length * p.density), c.id + p.id);
        const add = spots.map((s, n) => ({ ...newImage(deco.get(p.decor[n % p.decor.length])!, s.x, s.y, s.size, s.size), rotation: s.rotation, order: -1 }));
        if (badgeTex && c.id === first) {
          const s = badgeSpot(c.quests);
          add.push({ ...newImage(badgeTex, s.x, s.y, badgeW, 0.8), hover: [`Версия ${version}`], order: 5 });
        }
        c.images = [...keep, ...add];
      }
      imageSel = null;
    });

  function stripDeco() {
    for (const c of book.chapters) if (imagesOf(c).some(isDeco)) c.images = imagesOf(c).filter((i) => !isDeco(i));
    imageSel = null;
  }

  // ---- тема

  const setTheme = (k: string, v: string) => (theme = { ...theme, [k]: v });
  const pickTile = (id: string) =>
    run('tile', async () => {
      const { texture } = await putPicture(slug, id, tilePng.get(id)!, 'tile');
      setTheme('background', bgValue({ ...bg, texture, tile: bg.texture.startsWith('ftblibrary:') ? 32 : bg.tile, color: bg.texture.startsWith('ftblibrary:') ? '#F0FFFFFF' : bg.color }));
    });
  const ownTile = () =>
    run('tile', async () => {
      const bytes = await pickPng();
      if (!bytes) return;
      const { texture, w } = await putPicture(slug, 'bg_own', bytes, 'tile');
      setTheme('background', bgValue({ texture, color: '#F0FFFFFF', tile: Math.max(16, Math.min(256, w)) }));
    });
  const colorKey = (k: string, rgb: string) => setTheme(k, withAlpha(rgb, argb(themeValue(theme, k))?.a ?? 255));

  const LINE_KEYS: [string, string][] = [
    ['dependency_line_completed_color', 'Связь пройдена'],
    ['dependency_line_uncompleted_color', 'Связь не пройдена'],
    ['quest_not_started_color', 'Рамка квеста'],
    ['quest_completed_color', 'Рамка выполненного'],
  ];
</script>

<div class="dp">
  <div class="hd">
    <span class="big"><Icon name="sparkles" size={22} /></span>
    <div>
      <h4 class="disp">Оформление</h4>
      <div class="sub">Холст слева — как книга в игре</div>
    </div>
  </div>

  {#if error}<p class="err small pad">{error}</p>{/if}

  <section>
    <div class="row"><span class="lbl">Готовые наборы</span>{#if decoCount}<button class="lnk small" disabled={readOnly} onclick={stripDeco}>снять украшения ({decoCount})</button>{/if}</div>
    <div class="presets">
      {#each PRESETS as p (p.id)}
        <button class="preset fx" disabled={readOnly || !!busy} onclick={() => applyPreset(p)} title={p.desc} style="background-image:url({tileUrl.get(p.tile)})">
          <span class="sp">
            {#each p.decor.slice(0, 3) as d, n (n)}<img src={spriteUrl.get(d)} alt="" />{/each}
          </span>
          <b>{busy === `preset:${p.id}` ? 'Кладу…' : p.name}</b>
        </button>
      {/each}
    </div>
    <label class="chk"><input type="checkbox" bind:checked={everywhere} /> во всех главах (иначе — только в этой)</label>
    {#if version}<label class="chk"><input type="checkbox" bind:checked={withBadge} /> плашка версии «v{version}» в первой главе</label>{/if}
    <p class="small muted">Набор ставит фон, цвета связей и рамок, форму квестов и украшения вокруг квестов. Твои картинки остаются.</p>
  </section>

  <section>
    <div class="row"><span class="lbl">Картинки главы</span><span class="mono small">{imgs.length}</span></div>
    <div class="adds">
      <button class="btn sm fx" disabled={readOnly || !!busy} onclick={() => addOwn(true)} title="PNG любой формы, встанет над квестами"><Icon name="image" size={14} />Логотип</button>
      <button class="btn sm fx" disabled={readOnly || !!busy} onclick={() => addOwn(false)} title="PNG до 1024 точек, до 512 КБ"><Icon name="upload" size={14} />Свой PNG</button>
      <button class="btn sm fx" disabled={readOnly || !!busy} onclick={() => (sprites = !sprites)}><Icon name="sparkles" size={14} />Пиксель-арт</button>
      <button class="btn sm fx" disabled={readOnly || !!busy} onclick={() => (itemPick = true)}><Icon name="cube" size={14} />Предмет</button>
      <button class="btn sm fx" disabled={readOnly || !!busy} onclick={addBadge} title="Пластина с номером версии из названия книги"><Icon name="flag" size={14} />Версия</button>
    </div>
    {#if sprites}
      <div class="sprites">
        {#each SPRITES as s (s.id)}
          <button class="spr fx" disabled={!!busy} onclick={() => addSprite(s.id)} title={s.name}><img src={spriteUrl.get(s.id)} alt="" /><span>{s.name}</span></button>
        {/each}
      </div>
    {/if}
    {#if imgs.length}
      <div class="list">
        {#each imgs as im, i (i)}
          <button class="it fx" class:on={imageSel === i} onclick={() => (imageSel = i)}>
            <span class="th">{#if tex(im.image)}<span style="background-image:url({tex(im.image)})"></span>{:else}?{/if}</span>
            <span class="nm mono">{im.image.split('/').pop()?.replace(/\.png$/, '')}</span>
            {#if isDeco(im)}<em>набор</em>{/if}
          </button>
        {/each}
      </div>
    {:else}
      <p class="small muted">Картинок нет. Логотип, плашка версии, листья и искры — всё здесь; на холсте их можно двигать, тянуть и крутить.</p>
    {/if}
  </section>

  {#if sel && imageSel !== null}
    <section class="edit">
      <div class="row"><span class="lbl">Картинка</span><span class="mono small" title={sel.image}>{sel.image.length > 34 ? '…' + sel.image.slice(-32) : sel.image}</span></div>
      <div class="grid4">
        <label>X<input class="input sm mono" disabled={readOnly} value={sel.x} onchange={(e) => patch({ x: num(e.currentTarget.value, -1e5, 1e5, sel.x) })} /></label>
        <label>Y<input class="input sm mono" disabled={readOnly} value={sel.y} onchange={(e) => patch({ y: num(e.currentTarget.value, -1e5, 1e5, sel.y) })} /></label>
        <label>Ширина<input class="input sm mono" disabled={readOnly} value={sel.width} onchange={(e) => patch({ width: num(e.currentTarget.value, 0.05, 64, sel.width) })} /></label>
        <label>Высота<input class="input sm mono" disabled={readOnly} value={sel.height} onchange={(e) => patch({ height: num(e.currentTarget.value, 0.05, 64, sel.height) })} /></label>
      </div>
      <label class="rng">Поворот <span class="mono">{sel.rotation}°</span><input type="range" min="-180" max="180" step="5" disabled={readOnly} value={sel.rotation} oninput={(e) => patch({ rotation: +e.currentTarget.value })} /></label>
      <label class="rng">Непрозрачность <span class="mono">{Math.round((sel.alpha / 255) * 100)}%</span><input type="range" min="0" max="255" disabled={readOnly} value={sel.alpha} oninput={(e) => patch({ alpha: +e.currentTarget.value })} /></label>
      <div class="row">
        <label class="clr">Окраска <input type="color" disabled={readOnly} value={colorHex(sel.color)} oninput={(e) => patch({ color: parseInt(e.currentTarget.value.slice(1), 16) })} />{#if (sel.color & 0xffffff) !== 0xffffff}<button class="lnk small" onclick={() => patch({ color: 0xffffff })}>без</button>{/if}</label>
        <span class="layer">Слой <span class="mono">{sel.order}</span><button class="btn sm ghost fx" disabled={readOnly} onclick={() => layer(-1)} aria-label="Ниже"><Icon name="down" size={13} /></button><button class="btn sm ghost fx" disabled={readOnly} onclick={() => layer(1)} aria-label="Выше"><Icon name="up" size={13} /></button></span>
      </div>
      <span class="lbl">Подсказка при наведении</span>
      <textarea class="input area" disabled={readOnly} value={sel.hover.join('\n')} oninput={(e) => patch({ hover: e.currentTarget.value ? e.currentTarget.value.split('\n') : [] })} placeholder="Например: «Добро пожаловать в Эдем»"></textarea>
      <span class="lbl">Ссылка по щелчку</span>
      <input class="input mono" disabled={readOnly} value={sel.click} onchange={(e) => patch({ click: e.currentTarget.value.trim() })} placeholder="https://… — необязательно" />
      {#if sel.click && !/^https?:\/\/\S+$/.test(sel.click)}<p class="small warn">FTB откроет только ссылку вида https://…</p>{/if}
      <span class="lbl">Показывать</span>
      <select class="input" disabled={readOnly} value={sel.dependency} onchange={(e) => patch({ dependency: e.currentTarget.value })}>
        <option value="">всегда</option>
        {#each chapter.quests as q (q.id)}<option value={q.id}>после квеста «{questName(q, names)}»</option>{/each}
      </select>
      <label class="chk"><input type="checkbox" disabled={readOnly} checked={sel.dev} onchange={(e) => patch({ dev: e.currentTarget.checked })} /> только в режиме редактора FTB (заметка для себя)</label>
      {#if !readOnly}
        <div class="row">
          <button class="btn sm ghost fx" onclick={duplicate}><Icon name="copy" size={14} />Копия</button>
          <button class="btn sm danger fx" onclick={remove}><Icon name="trash" size={14} />Убрать</button>
        </div>
      {/if}
    </section>
  {/if}

  <section>
    <span class="lbl">Квесты</span>
    <label class="two">Форма в книге
      <select class="input sm" disabled={readOnly} bind:value={book.defaultShape}>
        {#each SHAPES as s (s)}<option value={s}>{SHAPE_NAMES[s]}</option>{/each}
      </select>
    </label>
    <label class="two">Форма в главе
      <select class="input sm" disabled={readOnly} bind:value={book.chapters[chIndex].defaultShape}>
        <option value="">как в книге</option>
        {#each SHAPES as s (s)}<option value={s}>{SHAPE_NAMES[s]}</option>{/each}
      </select>
    </label>
    <label class="chk"><input type="checkbox" disabled={readOnly} checked={!!chapter.hideLines} onchange={(e) => (book.chapters[chIndex].hideLines = e.currentTarget.checked)} /> скрыть линии связей в главе</label>
    <p class="small muted">Форма и размер отдельного квеста — в его карточке (режим «Квесты»).</p>
  </section>

  <section>
    <div class="row"><span class="lbl">Книга: фон и цвета</span>{#if themed}<button class="lnk small" disabled={readOnly} onclick={() => (theme = Object.fromEntries(Object.keys(THEME_DEFAULTS).map((k) => [k, ''])))}>как у мода</button>{/if}</div>
    <div class="tiles">
      {#each TILES as t (t.id)}
        <button class="tile fx" disabled={readOnly || !!busy} onclick={() => pickTile(t.id)} title={t.name} style="background-image:url({tileUrl.get(t.id)})" class:on={bg.texture.includes(`/${t.id}_`)}></button>
      {/each}
      <button class="tile own fx" disabled={readOnly || !!busy} onclick={ownTile} title="Своя плитка фона: квадратный PNG 16–512"><Icon name="upload" size={14} /></button>
    </div>
    <div class="row">
      <span class="small">Сейчас: {bg.texture.startsWith('ftblibrary:') ? 'фон FTB' : (TILES.find((t) => bg.texture.includes(`/${t.id}_`))?.name ?? 'свой')}</span>
      {#if !bg.texture.startsWith('ftblibrary:')}
        <label class="rng in">яркость<input type="range" min="40" max="255" disabled={readOnly} value={argb(bg.color)?.a ?? 255} oninput={(e) => setTheme('background', bgValue({ ...bg, color: withAlpha(rgbOf(bg.color), +e.currentTarget.value) }))} /></label>
      {/if}
    </div>
    <div class="colors">
      {#each LINE_KEYS as [k, name] (k)}
        <label class="clr">{name}<input type="color" disabled={readOnly} value={rgbOf(themeValue(theme, k))} oninput={(e) => colorKey(k, e.currentTarget.value)} /></label>
      {/each}
    </div>
    <label class="rng">Толщина связей <span class="mono">{themeValue(theme, 'dependency_line_thickness')}</span><input type="range" min="0.05" max="0.5" step="0.01" disabled={readOnly} value={themeValue(theme, 'dependency_line_thickness')} oninput={(e) => setTheme('dependency_line_thickness', String(+(+e.currentTarget.value).toFixed(2)))} /></label>
    <p class="small muted">Тема пишется в <span class="mono">{place}/ftbquests/ftb_quests_theme.txt</span> — только изменённое, остальное берётся из FTB Quests. Проверено на FTB Quests для 1.20.1.</p>
  </section>
</div>

{#if itemPick}
  <ItemPicker {slug} {reg} {mods} title="Картинка — текстура предмета" withCount={false} onclose={() => (itemPick = false)} onpick={(it) => addItem(it.id)} />
{/if}

<style>
  .warn {
    margin: 0;
    color: var(--warn);
  }
  .dp {
    display: grid;
    align-content: start;
    min-height: 0;
    overflow: auto;
  }
  .hd {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 14px 16px;
    border-bottom: 1px solid var(--line);
  }
  .big {
    width: 46px;
    height: 46px;
    border-radius: 13px;
    background: #211c12;
    color: #ffc44d;
    display: grid;
    place-items: center;
    flex: none;
  }
  h4 {
    margin: 0;
    font-size: 15px;
  }
  .sub {
    color: var(--ink-3);
    font-size: 12px;
  }
  section {
    display: grid;
    gap: 8px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .pad {
    padding: 8px 16px 0;
  }
  .err {
    color: #ff9b9b;
  }
  .lnk {
    border: 0;
    background: none;
    color: #ffc44d;
    cursor: pointer;
    padding: 0;
  }
  .presets {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .preset {
    height: 64px;
    border: 0;
    border-radius: 10px;
    background-size: 64px;
    image-rendering: pixelated;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12);
    display: grid;
    align-content: space-between;
    padding: 6px 8px;
    cursor: pointer;
    text-align: left;
    color: #fff;
  }
  .preset:hover {
    box-shadow: inset 0 0 0 2px #ffc44d;
  }
  .preset b {
    font-size: 12px;
    text-shadow: 0 1px 2px #000;
  }
  .sp {
    display: flex;
    gap: 2px;
  }
  .sp img,
  .spr img {
    width: 20px;
    height: 20px;
    image-rendering: pixelated;
  }
  .chk {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .adds {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .sprites {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 4px;
  }
  .spr {
    display: grid;
    justify-items: center;
    gap: 3px;
    padding: 6px 2px;
    border: 0;
    border-radius: 8px;
    background: #12141b;
    color: var(--ink-3);
    font-size: 10px;
    cursor: pointer;
  }
  .spr img {
    width: 28px;
    height: 28px;
  }
  .spr:hover {
    box-shadow: inset 0 0 0 1px #ffc44d;
  }
  .list {
    display: grid;
    gap: 2px;
    max-height: 168px;
    overflow: auto;
  }
  .it {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 6px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-2);
    cursor: pointer;
    text-align: left;
  }
  .it.on {
    background: #211c12;
    box-shadow: inset 0 0 0 1px #ffc44d;
  }
  .th {
    width: 22px;
    height: 22px;
    flex: none;
    display: grid;
    place-items: center;
    background: #8b8b8b;
    color: #ff9b9b;
    font-size: 11px;
  }
  .th span {
    width: 100%;
    height: 100%;
    background-size: 100% auto;
    background-repeat: no-repeat;
    image-rendering: pixelated;
  }
  .nm {
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
  }
  .it em {
    font-size: 10px;
    color: var(--ink-4);
    font-style: normal;
  }
  .grid4 {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 5px;
  }
  .grid4 label {
    display: grid;
    gap: 2px;
    font-size: 11px;
    color: var(--ink-3);
  }
  .grid4 input {
    width: 100%;
    min-width: 0;
  }
  .rng {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 2px 8px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .rng input {
    grid-column: 1 / -1;
  }
  .rng.in {
    display: flex;
    align-items: center;
  }
  .clr {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .clr input {
    width: 28px;
    height: 22px;
    padding: 0;
    border: 0;
    background: none;
  }
  .layer {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .area {
    min-height: 52px;
    resize: vertical;
    font: inherit;
    font-size: 13px;
  }
  .two {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .two select {
    width: 150px;
  }
  .tiles {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
  }
  .tile {
    width: 38px;
    height: 38px;
    border: 0;
    border-radius: 8px;
    background-size: 38px;
    image-rendering: pixelated;
    cursor: pointer;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .tile.on {
    box-shadow: inset 0 0 0 2px #ffc44d;
  }
  .tile.own {
    display: grid;
    place-items: center;
    background: #12141b;
    color: var(--ink-3);
  }
  .colors {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
</style>
