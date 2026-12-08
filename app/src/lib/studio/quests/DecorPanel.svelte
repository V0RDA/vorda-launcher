<!-- Оформление книги: готовые наборы в один клик, картинки на холсте главы (свой PNG, пиксель-арт Студии, текстура
     предмета), формы квестов и линии, фон и цвета темы FTB Quests. Всё пиксель-арт, нарисованный кодом, — без ИИ-картинок. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { iconOf, texId, wantIcons } from './api';
  import { THEME_DEFAULTS, PRESETS, badgeSpot, bgValue, imagesOf, isDeco, newImage, parseBg, rgbOf, argb, scatter, themeValue, withAlpha, type Preset } from './decor';
  import ItemPicker from './ItemPicker.svelte';
  import ShapeGlyph from './ShapeGlyph.svelte';
  import { ColorPick, Field, Group, Segmented, Slider, Stepper, Toggle } from '$lib/ui';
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

  const LINE_KEYS: [string, string][] = [
    ['dependency_line_completed_color', 'Связь пройдена'],
    ['dependency_line_uncompleted_color', 'Связь не пройдена'],
    ['quest_not_started_color', 'Рамка квеста'],
    ['quest_completed_color', 'Рамка выполненного'],
  ];
</script>

<div class="dp">
  <div class="hd">
    <div class="ht">
      <h4 class="disp">Оформление</h4>
      <div class="sub">Холст слева — как книга в игре</div>
    </div>
  </div>

  {#if error}<p class="err small pad">{error}</p>{/if}

  <div class="groups">
    <Group title="Готовые наборы" id="quests.decor.presets" hint="Фон, цвета связей и рамок, форма квестов и украшения вокруг квестов. Твои картинки остаются.">
      {#snippet actions()}
        {#if decoCount}<button class="btn sm ghost fx" disabled={readOnly} onclick={stripDeco} title="Убрать украшения наборов из всех глав">Снять ({decoCount})</button>{/if}
      {/snippet}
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
      <Toggle checked={everywhere} label="Во всех главах" hint="Иначе — только в этой" onchange={(v) => (everywhere = v)} />
      {#if version}<Toggle checked={withBadge} label="Плашка версии «v{version}»" hint="В первой главе" onchange={(v) => (withBadge = v)} />{/if}
    </Group>

    <Group title="Картинки главы" id="quests.decor.images" count={imgs.length}>
      <div class="adds">
        <button class="btn sm fx" disabled={readOnly || !!busy} onclick={() => addOwn(true)} title="PNG любой формы, встанет над квестами"><Icon name="image" size={14} />Логотип</button>
        <button class="btn sm fx" disabled={readOnly || !!busy} onclick={() => addOwn(false)} title="PNG до 1024 точек, до 512 КБ"><Icon name="upload" size={14} />Свой PNG</button>
        <button class="btn sm fx" class:on={sprites} disabled={readOnly || !!busy} aria-expanded={sprites} onclick={() => (sprites = !sprites)}><Icon name="sparkles" size={14} />Пиксель-арт</button>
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
            <button class="it fx" class:on={imageSel === i} onclick={() => (imageSel = i)} title={im.image}>
              <span class="th">{#if tex(im.image)}<span style="background-image:url({tex(im.image)})"></span>{:else}?{/if}</span>
              <span class="nm mono">{im.image.split('/').pop()?.replace(/\.png$/, '')}</span>
              {#if isDeco(im)}<em>набор</em>{/if}
            </button>
          {/each}
        </div>
      {:else}
        <p class="small muted">Картинок нет. Логотип, плашка версии, листья и искры — всё здесь; на холсте их можно двигать, тянуть и крутить.</p>
      {/if}
    </Group>

    {#if sel && imageSel !== null}
      <Group title="Картинка" id="quests.decor.image">
        {#snippet actions()}<span class="mono small path" title={sel.image}>{sel.image.split('/').pop()}</span>{/snippet}
        <div class="nums">
          <Stepper label="X" value={sel.x} step={0.5} min={-1e5} max={1e5} disabled={readOnly} onchange={(v) => patch({ x: v })} />
          <Stepper label="Y" value={sel.y} step={0.5} min={-1e5} max={1e5} disabled={readOnly} onchange={(v) => patch({ y: v })} />
          <Stepper label="Ширина" value={sel.width} step={0.25} min={0.05} max={64} disabled={readOnly} onchange={(v) => patch({ width: v })} />
          <Stepper label="Высота" value={sel.height} step={0.25} min={0.05} max={64} disabled={readOnly} onchange={(v) => patch({ height: v })} />
        </div>
        <Slider label="Поворот" unit="°" value={sel.rotation} min={-180} max={180} step={5} disabled={readOnly} onchange={(v) => patch({ rotation: v })} />
        <Slider label="Непрозрачность" unit="%" value={Math.round((sel.alpha / 255) * 100)} min={0} max={100} disabled={readOnly} onchange={(v) => patch({ alpha: Math.round((v / 100) * 255) })} />
        <div class="nums">
          <ColorPick label="Окраска" value={colorHex(sel.color)} disabled={readOnly} onchange={(v) => patch({ color: parseInt(v.slice(-6), 16) })} />
          <Stepper label="Слой" hint="больше — выше" int value={sel.order} min={-1000} max={1000} disabled={readOnly} onchange={(v) => patch({ order: v })} />
        </div>
        {#if (sel.color & 0xffffff) !== 0xffffff && !readOnly}<button class="btn sm ghost fx self" onclick={() => patch({ color: 0xffffff })}>Без окраски</button>{/if}
        <Field label="Подсказка при наведении">
          <textarea class="input area" disabled={readOnly} value={sel.hover.join('\n')} oninput={(e) => patch({ hover: e.currentTarget.value ? e.currentTarget.value.split('\n') : [] })} placeholder="Например: «Добро пожаловать в Эдем»"></textarea>
        </Field>
        <Field label="Ссылка по щелчку" hint={sel.click && !/^https?:\/\/\S+$/.test(sel.click) ? 'FTB откроет только ссылку вида https://…' : undefined}>
          <input class="input mono wide" disabled={readOnly} value={sel.click} onchange={(e) => patch({ click: e.currentTarget.value.trim() })} placeholder="https://… — необязательно" />
        </Field>
        <Segmented
          label="Показывать"
          full
          disabled={readOnly}
          value={sel.dependency ? 'after' : 'always'}
          options={[
            { value: 'always', label: 'Всегда' },
            { value: 'after', label: 'После квеста', disabled: !chapter.quests.length },
          ]}
          onchange={(v) => patch({ dependency: v === 'after' ? (chapter.quests[0]?.id ?? '') : '' })}
        />
        {#if sel.dependency}
          <select class="input wide" disabled={readOnly} value={sel.dependency} onchange={(e) => patch({ dependency: e.currentTarget.value })} aria-label="После какого квеста">
            {#each chapter.quests as q (q.id)}<option value={q.id}>{questName(q, names)}</option>{/each}
          </select>
        {/if}
        <Toggle checked={sel.dev} label="Только в редакторе FTB" hint="Заметка для себя: игроки её не видят" disabled={readOnly} onchange={(v) => patch({ dev: v })} />
        {#if !readOnly}
          <div class="acts">
            <button class="btn fx" onclick={duplicate}><Icon name="copy" size={14} />Копия</button>
            <button class="btn danger fx" onclick={remove}><Icon name="trash" size={14} />Удалить</button>
          </div>
        {/if}
      </Group>
    {/if}

    <Group title="Квесты" id="quests.decor.shapes" hint="Форма и размер отдельного квеста — в его карточке (режим «Квесты»).">
      <Segmented label="Форма в книге" size="sm" disabled={readOnly} value={book.defaultShape} options={SHAPES.map((s) => ({ value: s, title: SHAPE_NAMES[s] }))} onchange={(v) => (book.defaultShape = v)}>
        {#snippet item(o)}<ShapeGlyph shape={o.value} />{/snippet}
      </Segmented>
      <Segmented
        label="Форма в главе"
        size="sm"
        disabled={readOnly}
        value={chapter.defaultShape}
        options={[{ value: '', label: 'как в книге', title: 'Как в книге' }, ...SHAPES.map((s) => ({ value: s as string, title: SHAPE_NAMES[s] }))]}
        onchange={(v) => (book.chapters[chIndex].defaultShape = v)}
      >
        {#snippet item(o)}{#if o.value}<ShapeGlyph shape={o.value} />{:else}<span class="t">{o.label}</span>{/if}{/snippet}
      </Segmented>
      <Toggle checked={!!chapter.hideLines} label="Скрыть линии связей в главе" disabled={readOnly} onchange={(v) => (book.chapters[chIndex].hideLines = v)} />
    </Group>

    <Group title="Книга: фон и цвета" id="quests.decor.theme">
      {#snippet actions()}
        {#if themed}<button class="btn sm ghost fx" disabled={readOnly} onclick={() => (theme = Object.fromEntries(Object.keys(THEME_DEFAULTS).map((k) => [k, ''])))} title="Вернуть тему FTB Quests">Как у мода</button>{/if}
      {/snippet}
      <div class="tiles">
        {#each TILES as t (t.id)}
          <button class="tile fx" disabled={readOnly || !!busy} onclick={() => pickTile(t.id)} title={t.name} aria-label={t.name} style="background-image:url({tileUrl.get(t.id)})" class:on={bg.texture.includes(`/${t.id}_`)}></button>
        {/each}
        <button class="tile own fx" disabled={readOnly || !!busy} onclick={ownTile} title="Своя плитка фона: квадратный PNG 16–512" aria-label="Своя плитка фона"><Icon name="upload" size={14} /></button>
      </div>
      <span class="small now">Сейчас: {bg.texture.startsWith('ftblibrary:') ? 'фон FTB' : (TILES.find((t) => bg.texture.includes(`/${t.id}_`))?.name ?? 'свой')}</span>
      {#if !bg.texture.startsWith('ftblibrary:')}
        <Slider label="Яркость фона" unit="%" min={16} max={100} disabled={readOnly} value={Math.round(((argb(bg.color)?.a ?? 255) / 255) * 100)} onchange={(v) => setTheme('background', bgValue({ ...bg, color: withAlpha(rgbOf(bg.color), Math.round((v / 100) * 255)) }))} />
      {/if}
      <div class="colors">
        {#each LINE_KEYS as [k, name] (k)}
          <ColorPick label={name} value={themeValue(theme, k)} disabled={readOnly} onchange={(v) => setTheme(k, v)} />
        {/each}
      </div>
      <Slider label="Толщина связей" min={0.05} max={0.5} step={0.01} disabled={readOnly} value={+themeValue(theme, 'dependency_line_thickness')} onchange={(v) => setTheme('dependency_line_thickness', String(+v.toFixed(2)))} />
      <p class="small muted note">Тема пишется в <span class="mono" title="{place}/ftbquests/ftb_quests_theme.txt">{place}/ftbquests/ftb_quests_theme.txt</span> — только изменённое, остальное берётся из FTB Quests. Проверено на FTB Quests для 1.20.1.</p>
    </Group>
  </div>
</div>

{#if itemPick}
  <ItemPicker {slug} {reg} {mods} title="Картинка — текстура предмета" withCount={false} onclose={() => (itemPick = false)} onpick={(it) => addItem(it.id)} />
{/if}

<style>
  .dp {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    min-width: 0;
    min-height: 0;
    overflow: auto;
    overflow-x: hidden;
  }
  .hd {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 14px 16px;
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .ht {
    min-width: 0;
  }
  h4 {
    margin: 0;
    font-size: 15px;
  }
  .sub {
    color: var(--ink-3);
    font-size: 12px;
  }
  /* в широком листе группы встают в две колонки */
  .groups {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr));
    align-items: start;
    gap: 10px;
    padding: 12px;
    min-width: 0;
  }
  .pad {
    padding: 8px 16px 0;
  }
  .err {
    color: #ff9b9b;
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(118px, 1fr));
    gap: 6px;
  }
  .preset {
    height: 64px;
    min-width: 0;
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
    box-shadow: inset 0 0 0 2px var(--ac);
  }
  .preset b {
    font-size: 12px;
    text-shadow: 0 1px 2px #000;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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
  .adds {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(112px, 1fr));
    gap: 5px;
  }
  .adds :global(.btn) {
    justify-content: flex-start;
    min-width: 0;
  }
  .adds :global(.btn.on) {
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .sprites {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(64px, 1fr));
    gap: 4px;
  }
  .spr {
    display: grid;
    justify-items: center;
    gap: 3px;
    padding: 6px 2px;
    border: 0;
    border-radius: 8px;
    background: var(--bg-3);
    color: var(--ink-3);
    font-size: 10px;
    cursor: pointer;
    min-width: 0;
  }
  .spr span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .spr img {
    width: 28px;
    height: 28px;
  }
  .spr:hover {
    box-shadow: inset 0 0 0 1px var(--ac);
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
    min-width: 0;
    padding: 4px 6px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-2);
    cursor: pointer;
    text-align: left;
  }
  .it:hover {
    background: var(--fill);
  }
  .it.on {
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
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
    min-width: 0;
  }
  .it em {
    font-size: 10px;
    color: var(--ink-4);
    font-style: normal;
  }
  .path {
    max-width: 140px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink-3);
  }
  .nums {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
    gap: 8px;
    min-width: 0;
  }
  .self {
    justify-self: start;
  }
  .area {
    width: 100%;
    min-height: 52px;
    resize: vertical;
    font: inherit;
    font-size: 13px;
  }
  .wide {
    width: 100%;
    min-width: 0;
  }
  .acts {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    margin-top: 4px;
  }
  .acts :global(.btn) {
    justify-content: center;
  }
  .t {
    font-size: 11.5px;
    white-space: nowrap;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(38px, 1fr));
    gap: 5px;
  }
  .tile {
    aspect-ratio: 1;
    min-width: 0;
    border: 0;
    border-radius: 8px;
    background-size: 38px;
    image-rendering: pixelated;
    cursor: pointer;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .tile.on {
    box-shadow: inset 0 0 0 2px var(--ac);
  }
  .tile.own {
    display: grid;
    place-items: center;
    background: var(--bg-3);
    color: var(--ink-3);
  }
  .now {
    color: var(--ink-2);
  }
  .colors {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 8px;
    min-width: 0;
  }
  .note {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>

