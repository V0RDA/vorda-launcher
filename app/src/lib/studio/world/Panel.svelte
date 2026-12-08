<!-- Студия → «Мир и спавн» (docs/handoff/studio-world.md, концепт docs/concepts-07-12/studio-world.html, вариант A).
     Карта сборки: свой мир, постройка из Музея, файл .nbt/.schem/.litematic или результат ИИ-строителя. Где стоит
     постройка, где и куда глядя появляется игрок, правила мира, стартовый набор; «Играть» — сразу в этот мир.
     Стартовая книга — одна на сборку, в «Проверке и выпуске». -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { app } from '$lib/state/app.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import type { StudioPanelProps } from '../modules';
  import { api, fileBase64, nameOf, type Preview } from './api';
  import { fullId, loadRecent, plainName, pushRecent, saveRecent } from './items';
  import BuilderCard from './BuilderCard.svelte';
  import Edit3d from './Edit3d.svelte';
  import { duoRole, duoSaved, onDuoChanged } from '$lib/studio/duo/hook';
  import { newKey, opsCount } from './edits';
  import KitPicker from './KitPicker.svelte';
  import Slot from './Slot.svelte';
  import { facing, footprint, liftStructure, mb, moveStructure, norm, problems, rotateStructure, surfaceAt, topMap, type TopMap } from './map';
  import MapView from './MapView.svelte';
  import { PRESETS, presetFile, type Preset } from './presets';
  import View3d from './View3d.svelte';
  import { DEFAULT_CONFIG, RULES, type PlayPrep, type SaveReport, type SourceKind, type WorldConfig, type WorldState } from './types';

  let { slug, pack }: StudioPanelProps = $props();

  let st = $state<WorldState | null>(null);
  let cfg = $state<WorldConfig>(structuredClone(DEFAULT_CONFIG));
  let saved = $state('');
  let picking = $state(false);
  let busy = $state<'' | 'load' | 'pick' | 'save' | 'play' | 'undo' | 'remove'>('load');
  let error = $state('');
  let notes = $state<string[]>([]);
  let parts = $state(0);
  let report = $state<SaveReport | null>(null);
  let ask = $state<PlayPrep | null>(null);
  let confirmUndo = $state(false);
  let view3d = $state(false);
  let editing = $state(false);
  let allRules = $state(false);
  let preview = $state<Preview | null>(null);
  let top = $state<TopMap | null>(null);
  let previewKey = '';
  let previewErr = $state('');
  let staged = $state(0);
  let mapRef = $state<{ zoom: (k: number) => void; focus: () => void }>();

  const dirty = $derived(JSON.stringify(cfg) !== saved);
  const isStructure = $derived(cfg.mode === 'structure');
  const foot = $derived.by(() => {
    if (!isStructure || !cfg.source.size[0]) return null;
    const [w, l] = footprint(cfg.source.size, cfg.rotation);
    return { x: cfg.place[0], z: cfg.place[2], w, l };
  });
  const issues = $derived(st ? problems(cfg, { supportsStructure: st.supportsStructure, supportsSurface: st.supportsSurface, mc: st.mc }) : []);

  // Студия вдвоём: гость правит спавн, набор и правки, но карту и режим выбирает хозяин (ядро гостю их и не даст)
  let guest = $state(false);
  async function load() {
    busy = 'load';
    error = '';
    guest = duoRole(slug) === 'guest';
    try {
      // structuredClone — с обычного объекта: $state-прокси он не клонирует
      const s = await api.get(slug);
      st = s;
      if (s.config) {
        // старый config.json — без слоя правок
        const c = structuredClone(s.config);
        c.edits ??= [];
        c.editsOn ??= true;
        cfg = c;
        saved = JSON.stringify(cfg);
        picking = false;
      } else {
        cfg = { ...structuredClone(DEFAULT_CONFIG), name: pack.name || 'Мир', mode: st.supportsStructure ? 'structure' : 'template' };
        saved = '';
        picking = true;
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = '';
    }
  }
  $effect(() => {
    void slug;
    void load();
  });
  // друг сохранил «Мир и спавн» — файлы уже записаны, перечитываем
  $effect(() => onDuoChanged(slug, 'world', () => void load()));

  // Превью: мир-шаблон — область вокруг спавна мира; постройка — сама постройка с поворотом
  $effect(() => {
    const key = `${cfg.mode}|${cfg.source.kind}|${cfg.source.reference}|${cfg.rotation}|${staged}`;
    if (!cfg.source.kind || key === previewKey || picking) return;
    previewKey = key;
    const world = cfg.mode === 'template';
    previewErr = '';
    void api
      .preview(slug, world ? 'world' : 'structure', world ? cfg.source.reference : null, cfg.rotation)
      .then((p) => {
        if (previewKey !== key) return;
        preview = p;
        top = topMap(p.world, p.origin);
      })
      .catch((e) => {
        if (previewKey !== key) return;
        preview = null;
        top = null;
        previewErr = (e as Error).message;
      });
  });

  // Высота поверхности под точкой: мир-шаблон — по карте мира; постройка — по её верхним блокам
  function groundAt(x: number, z: number): number | null {
    if (!top) return null;
    if (!isStructure) return surfaceAt(top, x, z);
    const h = surfaceAt(top, x - cfg.place[0], z - cfg.place[2]);
    return h === null ? null : h + cfg.place[1];
  }
  function setSpawn(x: number, z: number) {
    const g = groundAt(x, z);
    cfg.spawn = [x, g === null ? cfg.spawn[1] : g + 1, z];
  }

  async function pick(kind: SourceKind, reference: string, file?: File) {
    busy = 'pick';
    error = '';
    try {
      const data = file ? await fileBase64(file) : null;
      const p = await api.pick(slug, kind, reference, file?.name ?? '', data);
      notes = p.warnings;
      parts = p.parts;
      cfg = {
        ...cfg,
        source: p.source,
        mode: p.mode,
        place: p.place,
        spawn: p.spawn,
        yaw: p.yaw,
        rotation: 0,
        name: cfg.version ? cfg.name : p.source.title || cfg.name,
        // правки относились к прежней постройке
        edits: [],
        editsOn: true,
      };
      staged++;
      picking = false;
      view3d = false;
      editing = false;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = '';
    }
  }
  function onFile(kind: SourceKind, e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    if (f.size > 32 * 1024 * 1024) {
      error = 'Файл больше 32 МБ.';
      return;
    }
    void pick(kind, f.name, f);
  }

  // Заготовка ИИ-строителя — тот же путь, что и файл с диска: превью, место, спавн, «Играть»
  async function pickPreset(p: Preset) {
    busy = 'pick';
    error = '';
    try {
      const f = await presetFile(p);
      busy = '';
      await pick('ai', f.name, f);
    } catch (e) {
      error = (e as Error).message;
      busy = '';
    }
  }
  let howTo = $state<'' | 'block' | 'we' | 'lite'>('');

  async function save(): Promise<boolean> {
    if (issues.length) {
      error = issues[0];
      return false;
    }
    busy = 'save';
    error = '';
    try {
      const r = await api.save(slug, $state.snapshot(cfg));
      report = r;
      cfg = structuredClone(r.config);
      saved = JSON.stringify(cfg);
      parts = r.parts;
      duoSaved(slug, 'world');
      st = await api.get(slug);
      return true;
    } catch (e) {
      error = (e as Error).message;
      return false;
    } finally {
      busy = '';
    }
  }

  async function play(choice: 'keep' | 'new' | null = null) {
    if ((dirty || !st?.templateBytes) && !(await save())) return;
    busy = 'play';
    ask = null;
    try {
      const p = await api.play(slug, choice);
      if (p.status === 'update') {
        ask = p;
        return;
      }
      if (p.created) toasts.ok('Мир готов', `«${p.name}» — запускаем сборку сразу в него.`);
      await app.launch(slug, p.world);
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = '';
    }
  }

  async function undo() {
    if (!confirmUndo) {
      confirmUndo = true;
      setTimeout(() => (confirmUndo = false), 4000);
      return;
    }
    confirmUndo = false;
    busy = 'undo';
    try {
      await api.undo(slug);
      toasts.ok('Откатили', 'Сборка вернулась к снимку до изменений карты. Миры игрока не тронуты.');
      report = null;
      previewKey = '';
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = '';
    }
  }

  function rule(key: string, def: boolean | number): boolean | number {
    return cfg.rules[key] ?? def;
  }
  function setRule(key: string, def: boolean | number, v: boolean | number) {
    const next = { ...cfg.rules };
    if (v === def) delete next[key];
    else next[key] = v;
    cfg.rules = next;
  }
  // Правила — названиями из меню игры (ru_ru), свой перевод — если ядро старое или ассетов нет
  const ruleName = (r: { key: string; label: string }) => st?.ruleNames?.[r.key] ?? r.label;

  // Стартовый набор: русские названия из игры и модов, иконки, поиск; null — поиск закрыт, −1 — новый предмет
  let kitPick = $state<number | null>(null);
  let namesTick = $state(0);
  const itemName = (id: string) => {
    void namesTick;
    return nameOf(fullId(id)) ?? plainName(id);
  };
  function pickKit(id: string, at: number) {
    if (at < 0) cfg.kit = [...cfg.kit, { key: newKey(), id, count: 1 }];
    else cfg.kit = cfg.kit.map((k, j) => (j === at ? { ...k, id } : k));
    saveRecent(slug, pushRecent(loadRecent(slug), id));
    kitPick = null;
  }

  const num = (v: string, d: number) => (Number.isFinite(Number(v)) && v.trim() !== '' ? Math.round(Number(v)) : d);
  const sizeText = (s: [number, number, number]) => `${s[0]} × ${s[1]} × ${s[2]}`;
  // Блоки модов, которых нет в сборке, и прочее, что игрок увидит сломанным, — жёлтым
  const isWarn = (n: string) => /воздух|пропасть/.test(n);
  const KINDS: Record<string, string> = { world: 'Свой мир', museum: 'Музей', file: 'Файл', ai: 'ИИ-строитель' };
</script>

<div class="sw">
  {#if busy === 'load' && !st}
    <p class="muted">Загружаю карту сборки…</p>
  {:else if !st}
    <div class="err" role="alert"><Icon name="alert" size={16} />{error || 'Не удалось открыть «Мир и спавн».'}</div>
  {:else if picking && guest}
    <p class="muted">Карту выбирает хозяин сборки — как только он её поставит, она появится здесь.</p>
  {:else if picking}
    <!-- Выбор карты -->
    <header class="hd">
      <div>
        <h3>Какую карту приложить к сборке?</h3>
        <p class="muted">Игрок нажмёт «Играть» — и окажется на ней. Minecraft {st.mc}{st.supportsStructure ? '' : ' — постройки в новом мире работают с 1.19, здесь доступен только мир-шаблон'}.</p>
      </div>
      {#if cfg.source.kind}<button class="btn sm ghost" onclick={() => (picking = false)}>Назад</button>{/if}
    </header>
    {#if !cfg.source.kind}
      <!-- Пустое состояние: как сделать свою карту -->
      <ol class="steps" aria-label="Как сделать свою карту">
        <li>
          <img src="/studio/world/preset-mill.jpg" alt="Кадр сцены ИИ-строителя: мельница ночью в тумане" loading="lazy" />
          <b><span class="n">1</span>Возьми постройку</b>
          <span class="muted tiny">Заготовку ИИ-строителя, свой файл, снимок из игры или готовый мир — ниже.</span>
        </li>
        <li>
          <img src="/studio/world/step-map.jpg" alt="Карта панели: постройка сверху и точка появления игрока" loading="lazy" />
          <b><span class="n">2</span>Поставь её и выбери спавн</b>
          <span class="muted tiny">Карта сверху и 3D покажут, где стоит постройка и куда смотрит игрок.</span>
        </li>
        <li>
          <img src="/studio/world/step-play.jpg" alt="Кадр из игры: мельница и пшеничное поле со спавна" loading="lazy" />
          <b><span class="n">3</span>Нажми «Играть»</b>
          <span class="muted tiny">Студия создаст мир, игра откроется сразу в нём. Игроки сборки получат его копию.</span>
        </li>
      </ol>
    {/if}
    <div class="src">
      <section class="card ai">
        <h4><Icon name="wand" size={16} />Построить с ИИ-строителем</h4>
        <p class="muted small">Строитель собирает сцену — постройку, рельеф и детали. Посмотришь превью и поставишь её в мир.</p>
        <BuilderCard mc={st.mc} {slug} pack={pack.name} loader={st.loader} disabled={busy !== '' || !st.supportsStructure} onfile={(f) => pick('ai', f.name, f)} />
        <span class="muted tiny">Готовые сцены — без ожидания:</span>
        <div class="presets">
          {#each PRESETS as p (p.id)}
            <button class="preset" disabled={busy !== '' || !st.supportsStructure} title={st.supportsStructure ? '' : 'Постройки в новом мире работают с Minecraft 1.19'} onclick={() => pickPreset(p)}>
              <img src={p.image} alt="" loading="lazy" />
              <span class="pt"><b>{p.title}</b><small class="muted">{p.about}</small><small class="mono muted">{sizeText(p.size)}</small></span>
            </button>
          {/each}
        </div>
        <p class="muted tiny">Есть файл от строителя (.zip или .nbt)? Приложи его:</p>
        <label class="drop slim" class:off={!st.supportsStructure}>
          <span>Приложить результат строителя</span>
          <input type="file" class="sr" accept=".zip,.nbt" disabled={busy !== '' || !st.supportsStructure} onchange={(e) => onFile('ai', e)} />
        </label>
      </section>
      <section class="card">
        <h4><Icon name="upload" size={16} />Файл постройки</h4>
        <p class="muted small">.nbt (блок структуры), .schem (WorldEdit), .litematic (Litematica) — до 32 МБ.</p>
        <label class="drop" class:off={!st.supportsStructure}>
          <span>Выбрать файл</span>
          <input type="file" class="sr" accept=".nbt,.schem,.schematic,.litematic" disabled={busy !== '' || !st.supportsStructure} onchange={(e) => onFile('file', e)} />
        </label>
        <div class="how">
          <span class="muted tiny">Как получить файл из своей постройки:</span>
          <div class="seg" role="tablist">
            <button role="tab" aria-selected={howTo === 'block'} class:on={howTo === 'block'} onclick={() => (howTo = howTo === 'block' ? '' : 'block')}>Блок структуры</button>
            <button role="tab" aria-selected={howTo === 'we'} class:on={howTo === 'we'} onclick={() => (howTo = howTo === 'we' ? '' : 'we')}>WorldEdit</button>
            <button role="tab" aria-selected={howTo === 'lite'} class:on={howTo === 'lite'} onclick={() => (howTo = howTo === 'lite' ? '' : 'lite')}>Litematica</button>
          </div>
          {#if howTo === 'block'}
            <ol class="tiny">
              <li>В мире с читами: <code>/give @s structure_block</code>, поставь блок у угла постройки.</li>
              <li>Режим «Сохранение», имя (например, <code>dom</code>), размер — до 48 по каждой стороне.</li>
              <li>«Сохранить». Файл: <code>saves/&lt;мир&gt;/generated/minecraft/structures/dom.nbt</code>.</li>
            </ol>
          {:else if howTo === 'we'}
            <ol class="tiny">
              <li>Встань в углу и введи <code>//pos1</code>, в противоположном — <code>//pos2</code>.</li>
              <li><code>//copy</code>, затем <code>//schem save dom</code>.</li>
              <li>Файл: <code>config/worldedit/schematics/dom.schem</code> — без ограничения 48 блоков.</li>
            </ol>
          {:else if howTo === 'lite'}
            <ol class="tiny">
              <li>Палкой (инструмент Litematica) в режиме выделения отметь два угла постройки.</li>
              <li>Меню Litematica (клавиша M) → сохранение схемы (Save Schematic), имя.</li>
              <li>Файл: <code>schematics/&lt;имя&gt;.litematic</code> в папке сборки.</li>
            </ol>
          {/if}
        </div>
      </section>
      <section class="card">
        <h4><Icon name="worlds" size={16} />Свой мир</h4>
        <p class="muted small">Готовая карта из этой сборки. У игрока появится её копия — без твоего инвентаря.</p>
        <div class="list">
          {#each st.worlds as w (w.folder)}
            <button class="li" disabled={busy !== ''} onclick={() => pick('world', w.folder)}>
              <span class="tx">{w.name}{#if w.studio}<small> · создан Студией</small>{/if}</span><small class="mono">{mb(w.bytes)}</small>
            </button>
          {:else}
            <p class="muted small">В сборке пока нет миров. Создай мир в игре — он появится здесь.</p>
          {/each}
        </div>
        <p class="muted tiny">Мир с Витрины Музея сначала поставь в сборку («Скачать мир» в карточке работы) — он появится в этом списке.</p>
      </section>
      <section class="card">
        <h4><Icon name="cube" size={16} />Музей</h4>
        <p class="muted small">Постройка, снятая в игре клавишей O (VORDA Nexus).</p>
        <div class="list">
          {#each st.museum as b (b.id)}
            <button class="li" disabled={busy !== '' || !st.supportsStructure} onclick={() => pick('museum', b.id)}>
              <span class="tx">{b.title}</span><small class="mono">{sizeText(b.size)}</small>
            </button>
          {:else}
            <p class="muted small">Снимков пока нет. В игре со сборкой VORDA нажми O, выдели постройку и сохрани — снимок появится здесь.</p>
          {/each}
        </div>
      </section>
    </div>
    {#if busy === 'pick'}<p class="muted">Читаю карту…</p>{/if}
    {#if error}<div class="err" role="alert"><Icon name="alert" size={16} />{error}</div>{/if}
  {:else}
    <!-- Редактор -->
    <header class="hd">
      <span class="tag sky">{KINDS[cfg.source.kind] ?? 'Карта'}</span>
      <b class="title">{cfg.source.title}</b>
      {#if isStructure}<span class="muted small mono">{sizeText(cfg.source.size)} · {cfg.source.blocks.toLocaleString('ru-RU')} блоков{parts ? ` · частей: ${parts}` : ''}</span>{/if}
      <span class="grow"></span>
      {#if !guest}<button class="btn sm ghost" onclick={() => (picking = true)}>Сменить карту</button>{/if}
    </header>

    <div class="body">
      <div class="mapwrap">
        {#if editing && preview && isStructure}
          <Edit3d {slug} world={preview.world} rotation={cfg.rotation} bind:edits={cfg.edits} bind:editsOn={cfg.editsOn} />
        {:else if view3d && preview}
          <View3d world={preview.world} />
        {:else}
          {#key `${cfg.mode}|${cfg.source.kind}|${cfg.source.reference}`}
          <MapView
            bind:this={mapRef}
            map={isStructure ? null : top}
            build={isStructure ? top : null}
            {foot}
            spawn={{ x: cfg.spawn[0], z: cfg.spawn[2], yaw: cfg.yaw }}
            onspawn={setSpawn}
            onyaw={(y) => (cfg.yaw = y)}
            onplace={isStructure ? (x, z) => (cfg = moveStructure(cfg, x, z)) : undefined}
          />
          {/key}
        {/if}
        <div class="tools">
          <button class="btn sm glass" class:on={!view3d && !editing} onclick={() => ((view3d = false), (editing = false))}>Сверху</button>
          <button class="btn sm glass" class:on={view3d && !editing} disabled={!preview} onclick={() => ((view3d = true), (editing = false))}>3D</button>
          {#if isStructure}<button class="btn sm glass" class:on={editing} disabled={!preview} title="Поставить, убрать, заменить блоки, наполнить сундуки" onclick={() => (editing = true)}>Править</button>{/if}
          {#if !view3d && !editing}
            <button class="btn sm glass" aria-label="Ближе" onclick={() => mapRef?.zoom(1.4)}>+</button>
            <button class="btn sm glass" aria-label="Дальше" onclick={() => mapRef?.zoom(1 / 1.4)}>−</button>
            <button class="btn sm glass" onclick={() => mapRef?.focus()}>К спавну</button>
          {/if}
        </div>
        <div class="legend" class:hide={editing}>
          {#if previewErr}<span class="tag warn">{previewErr}</span>{/if}
          {#if !view3d && !editing}
            <span class="tag">◆ спавн — тяни · кружок на луче — взгляд</span>
            {#if isStructure}<span class="tag">▭ постройка — тяни{cfg.surface ? ' · высота — по земле' : ''}</span>{/if}
            {#if isStructure && cfg.generator === 'normal'}<span class="tag">рельеф вокруг появится по сиду в игре</span>{/if}
          {/if}
        </div>
      </div>

      <aside class="side">
        {#if !guest}
        <div class="seg" role="radiogroup" aria-label="Как отдать карту">
          <button role="radio" aria-checked={cfg.mode === 'template'} class:on={cfg.mode === 'template'} disabled={cfg.source.kind !== 'world'} title={cfg.source.kind !== 'world' ? 'Шаблоном идёт только свой мир' : ''} onclick={() => (cfg.mode = 'template')}>Мир-шаблон</button>
          <button role="radio" aria-checked={cfg.mode === 'structure'} class:on={cfg.mode === 'structure'} disabled={cfg.source.kind === 'world'} onclick={() => (cfg.mode = 'structure')}>Постройка в новом мире</button>
        </div>
        {/if}

        <section class="card">
          <div class="row"><span class="lbl">Точка появления</span><span class="grow"></span><span class="tag">взгляд: {facing(cfg.yaw)}</span></div>
          <div class="xyz">
            {#each ['X', 'Y', 'Z'] as a, i (a)}
              <label><i>{a}</i><input class="mono" inputmode="numeric" value={cfg.spawn[i]} onchange={(e) => (cfg.spawn[i] = num(e.currentTarget.value, cfg.spawn[i]))} /></label>
            {/each}
          </div>
          <div class="xyz two">
            <label><i>Поворот</i><input class="mono" inputmode="numeric" value={Math.round(cfg.yaw)} onchange={(e) => (cfg.yaw = norm(num(e.currentTarget.value, cfg.yaw)))} />°</label>
            <label><i>Наклон</i><input class="mono" inputmode="numeric" value={Math.round(cfg.pitch)} onchange={(e) => (cfg.pitch = Math.max(-90, Math.min(90, num(e.currentTarget.value, cfg.pitch))))} />°</label>
          </div>
          {#if isStructure && cfg.surface}<p class="muted tiny">Высота спавна считается от основания постройки: в игре она встанет на землю.</p>{/if}
        </section>

        {#if isStructure}
          <section class="card">
            <div class="row"><span class="lbl">Постройка</span></div>
            <div class="xyz">
              <label><i>X</i><input class="mono" inputmode="numeric" value={cfg.place[0]} onchange={(e) => (cfg = moveStructure(cfg, num(e.currentTarget.value, cfg.place[0]), cfg.place[2]))} /></label>
              <label class:dim={cfg.surface}><i>Y</i><input class="mono" inputmode="numeric" value={cfg.place[1]} onchange={(e) => (cfg = liftStructure(cfg, num(e.currentTarget.value, cfg.place[1])))} /></label>
              <label><i>Z</i><input class="mono" inputmode="numeric" value={cfg.place[2]} onchange={(e) => (cfg = moveStructure(cfg, cfg.place[0], num(e.currentTarget.value, cfg.place[2])))} /></label>
            </div>
            <div class="row"><span class="muted small">Поворот</span><span class="grow"></span>
              <div class="seg mini">
                {#each [0, 90, 180, 270] as r (r)}
                  <button class:on={cfg.rotation === r} onclick={() => (cfg = rotateStructure(cfg, r as 0 | 90 | 180 | 270))}>{r}°</button>
                {/each}
              </div>
            </div>
            <div class="row">
              <span class="muted small">Правки в 3D</span><span class="grow"></span>
              {#if cfg.edits.length}<span class="tag" class:warn={!cfg.editsOn}>{cfg.editsOn ? cfg.edits.length + ' · ' + opsCount(cfg.edits) + ' оп.' : 'выключены'}</span>{/if}
              <button class="btn sm ghost" disabled={!preview} onclick={() => (editing = true)}>{cfg.edits.length ? 'Открыть' : 'Править'}</button>
            </div>
            <label class="tg"><input type="checkbox" bind:checked={cfg.clearAir} /><span>Расчистить место <small>в объёме постройки всё, кроме её блоков, станет воздухом</small></span></label>
            <label class="tg" class:dim={!st.supportsSurface}><input type="checkbox" bind:checked={cfg.surface} disabled={!st.supportsSurface} /><span>На поверхности <small>высоту найдёт игра в центре постройки</small></span></label>
            {#if !cfg.surface && cfg.generator === 'normal'}
              <p class="muted tiny">Высота задана числом, а рельеф обычного мира заранее неизвестен: вокруг постройки могут остаться склоны и обрывы. Ровнее — «На поверхности» или плоский мир.</p>
            {/if}
            {#if cfg.surface}
              <label class="inl"><span class="muted small">Заглубить на</span><input class="mono" inputmode="numeric" value={cfg.sink} onchange={(e) => (cfg.sink = Math.max(0, Math.min(128, num(e.currentTarget.value, 0))))} /><span class="muted small">блоков</span></label>
            {/if}
          </section>
        {/if}

        <section class="card">
          <span class="lbl">Мир</span>
          <label class="fl"><span class="muted small">Название у игрока</span><input class="input sm" maxlength="48" bind:value={cfg.name} /></label>
          {#if isStructure}
            <label class="fl"><span class="muted small">Сид</span><input class="input sm mono" maxlength="32" placeholder="случайный — запомним при сохранении" bind:value={cfg.seed} /></label>
            <div class="row"><span class="muted small">Генерация</span><span class="grow"></span>
              <div class="seg mini">
                <button class:on={cfg.generator === 'normal'} onclick={() => (cfg.generator = 'normal')}>Обычная</button>
                <button class:on={cfg.generator === 'flat'} onclick={() => (cfg.generator = 'flat')}>Плоская</button>
                <button class:on={cfg.generator === 'void'} onclick={() => (cfg.generator = 'void')}>Пустота</button>
              </div>
            </div>
            {#if cfg.generator === 'normal'}<label class="tg"><input type="checkbox" bind:checked={cfg.structures} /><span>Деревни и храмы</span></label>{/if}
          {/if}
          <div class="row two">
            <select class="input sm" bind:value={cfg.difficulty} aria-label="Сложность">
              <option value="peaceful">Мирная</option><option value="easy">Лёгкая</option><option value="normal">Нормальная</option><option value="hard">Сложная</option>
            </select>
            <select class="input sm" bind:value={cfg.gamemode} aria-label="Режим игры">
              <option value="survival">Выживание</option><option value="adventure">Приключение</option><option value="creative">Творчество</option><option value="spectator">Наблюдатель</option>
            </select>
          </div>
          {#if isStructure}
            <div class="row"><span class="muted small">Время при старте</span><span class="grow"></span>
              <div class="seg mini">
                <button class:on={cfg.dayTime === 1000} onclick={() => (cfg.dayTime = 1000)}>Утро</button>
                <button class:on={cfg.dayTime === 6000} onclick={() => (cfg.dayTime = 6000)}>День</button>
                <button class:on={cfg.dayTime === 13000} onclick={() => (cfg.dayTime = 13000)}>Ночь</button>
              </div>
            </div>
          {/if}
          <label class="tg"><input type="checkbox" bind:checked={cfg.hardcore} /><span>Хардкор</span></label>
          <label class="tg"><input type="checkbox" bind:checked={cfg.cheats} /><span>Разрешить команды</span></label>
        </section>

        <section class="card">
          <div class="row"><span class="lbl">Правила</span><span class="grow"></span><button class="btn sm ghost" onclick={() => (allRules = !allRules)}>{allRules ? 'Короче' : 'Все'}</button></div>
          {#if !st.supportsRules}<p class="muted tiny">В Minecraft {st.mc} правила переименованы — их пока ставим только в level.dat нового мира.</p>{/if}
          {#each RULES.slice(0, allRules ? RULES.length : 3) as r (r.key)}
            {#if typeof r.def === 'boolean'}
              <label class="tg"><input type="checkbox" checked={rule(r.key, r.def) as boolean} onchange={(e) => setRule(r.key, r.def, e.currentTarget.checked)} /><span class="nm2">{ruleName(r)}<small class="id">{r.key}</small></span></label>
            {:else}
              <label class="inl"><span class="nm2 small">{ruleName(r)}<small class="id">{r.key}</small></span><span class="grow"></span><input class="mono" inputmode="numeric" value={rule(r.key, r.def)} onchange={(e) => setRule(r.key, r.def, Math.max(0, Math.min(4096, num(e.currentTarget.value, r.def as number))))} /></label>
            {/if}
          {/each}
        </section>

        <section class="card">
          <div class="row"><span class="lbl">Стартовый набор</span><span class="grow"></span>
            <button class="btn sm ghost" disabled={cfg.kit.length >= 36} onclick={() => (kitPick = kitPick === -1 ? null : -1)}><Icon name="plus" size={14} />Предмет</button>
          </div>
          {#if kitPick === -1}<KitPicker {slug} onpick={(id) => pickKit(id, -1)} onclose={() => (kitPick = null)} />{/if}
          {#each cfg.kit as k, i (i)}
            <div class="kit">
              <button class="kitem" title="Заменить предмет" onclick={() => (kitPick = kitPick === i ? null : i)}>
                <Slot {slug} id={fullId(k.id)} size={32} ontick={() => namesTick++} />
                <span class="nm2"><b>{itemName(k.id)}</b><small class="id">{fullId(k.id)}</small></span>
              </button>
              <input class="input sm mono n" aria-label="Сколько" inputmode="numeric" value={k.count} onchange={(e) => (k.count = Math.max(1, Math.min(6400, num(e.currentTarget.value, 1))))} />
              <button class="ibtn" aria-label="Убрать" onclick={() => (cfg.kit = cfg.kit.filter((_, j) => j !== i))}><Icon name="x" size={14} /></button>
            </div>
            {#if kitPick === i}<KitPicker {slug} onpick={(id) => pickKit(id, i)} onclose={() => (kitPick = null)} />{/if}
          {:else}
            <p class="muted tiny">Пусто — игрок начнёт с пустыми руками.</p>
          {/each}
          <p class="muted tiny">Стартовая книга — одна на всю сборку, её пишут в «Проверке и выпуске».</p>
        </section>

        <label class="tg card"><input type="checkbox" bind:checked={cfg.autostart} /><span>«Играть» в карточке — сразу в этот мир <small>иначе мир появится в списке миров</small></span></label>
        <button class="btn sm ghost danger-t" disabled={busy !== '' || !st.config} onclick={async () => { busy = 'remove'; try { await api.remove(slug); toasts.ok('Карту убрали', 'Вернуть можно откатом.'); await load(); } catch (e) { error = (e as Error).message; } finally { busy = ''; } }}>Убрать карту из сборки</button>
      </aside>
    </div>

    {#each notes as n (n)}<p class="note" class:warn={isWarn(n)}><Icon name={isWarn(n) ? 'alert' : 'info'} size={14} />{n}</p>{/each}
    {#if report}
      <div class="note ok">
        <Icon name="check" size={14} />
        <span>Сохранено: версия карты {report.config.version}, стартовый мир {mb(report.templateBytes)}{report.parts ? `, частей постройки: ${report.parts}` : ''}. {report.changed.join(' · ')}</span>
      </div>
      {#each report.warnings.filter((w) => !notes.includes(w)) as w (w)}<p class="note warn"><Icon name="alert" size={14} />{w}</p>{/each}
    {/if}
    {#if error}<div class="err" role="alert"><Icon name="alert" size={16} />{error}</div>{/if}

    <footer class="foot">
      <span class="tag ok"><Icon name="shield" size={12} />Перед изменением — снимок «Машины времени»</span>
      <span class="muted small">Мир игрока не перезаписывается: на новую версию карты спросим.</span>
      <span class="grow"></span>
      {#if st.canUndo}<button class="btn ghost" disabled={busy !== ''} onclick={undo}>{confirmUndo ? 'Точно откатить?' : 'Откатить'}</button>{/if}
      <button class="btn" disabled={busy !== '' || !dirty} onclick={save}>{busy === 'save' ? 'Сохраняю…' : dirty ? 'Сохранить' : 'Сохранено'}</button>
      <button class="btn primary" disabled={busy !== '' || issues.length > 0} title={issues[0] ?? ''} onclick={() => play()}><Icon name="play" size={16} />{busy === 'play' ? 'Готовлю мир…' : 'Играть в этот мир'}</button>
    </footer>
  {/if}

  {#if ask}
    <div class="ask" role="dialog" aria-modal="true" aria-labelledby="sw-ask">
      <div class="panel box">
        <h3 id="sw-ask">Карта обновилась</h3>
        <p class="muted">У тебя уже есть мир «{ask.name}» (версия карты {ask.haveVersion}). Он не будет перезаписан.</p>
        <button class="opt" onclick={() => play('new')}><b>Начать новую версию ({ask.newVersion})</b><span class="muted small">Прежний мир останется в списке с пометкой «версия карты {ask.haveVersion}» и датой создания.</span></button>
        <button class="opt" onclick={() => play('keep')}><b>Играть в свой мир</b><span class="muted small">Новую карту можно взять потом — здесь же.</span></button>
        <div class="row"><span class="grow"></span><button class="btn ghost" onclick={() => (ask = null)}>Отмена</button></div>
      </div>
    </div>
  {/if}
</div>

<style>
  .sw {
    display: grid;
    gap: 12px;
    position: relative;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .hd h3 {
    font-size: 17px;
  }
  .title {
    font-size: 15px;
  }
  .grow {
    flex: 1;
  }
  .small {
    font-size: 12.5px;
  }
  .tiny {
    font-size: 11.5px;
    line-height: 1.35;
  }
  .tag.sky {
    color: #7cc4ff;
    background: rgba(124, 196, 255, 0.14);
  }
  .card {
    background: var(--bg-2);
    border: 1px solid var(--line);
    border-radius: var(--r2);
    padding: 12px;
    display: grid;
    gap: 8px;
    align-content: start;
    min-width: 0;
  }
  .src {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }
  @media (max-width: 760px) {
    .src,
    .steps {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .steps {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .steps li {
    display: grid;
    gap: 5px;
    align-content: start;
  }
  .steps img {
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--fill);
  }
  .steps b {
    display: flex;
    gap: 7px;
    align-items: center;
    font-size: 13.5px;
  }
  .steps .n {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--fill-2);
    font-size: 11.5px;
  }
  .presets {
    display: grid;
    gap: 6px;
  }
  .preset {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 6px;
    border-radius: 10px;
    background: var(--fill);
    text-align: left;
    border: 1px solid transparent;
  }
  .preset:hover:not(:disabled) {
    background: var(--fill-2);
    border-color: var(--line-2);
  }
  .preset:disabled {
    opacity: 0.5;
  }
  .preset img {
    width: 128px;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    border-radius: 7px;
    flex: none;
  }
  .preset .pt {
    display: grid;
    gap: 2px;
    min-width: 0;
    font-size: 13px;
  }
  .preset small {
    font-size: 11.5px;
  }
  .drop.slim {
    height: 44px;
  }
  .how {
    display: grid;
    gap: 6px;
  }
  .how ol {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 3px;
  }
  .how code {
    font-size: 11px;
    padding: 0 4px;
    border-radius: 4px;
    background: var(--fill-2);
    word-break: break-all;
  }
  .how .seg {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .how .seg button {
    padding: 4px 9px;
    border-radius: 8px;
    font-size: 12px;
    background: var(--fill);
  }
  .how .seg button.on {
    background: var(--fill-2);
    color: var(--ink);
  }
  .src h4 {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 14.5px;
  }
  .list {
    display: grid;
    gap: 4px;
    max-height: 220px;
    overflow: auto;
  }
  .li {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 9px;
    border-radius: 9px;
    text-align: left;
    font-size: 13px;
    background: var(--fill);
  }
  .li:hover:not(:disabled) {
    background: var(--fill-2);
  }
  .li .tx {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .li small {
    color: var(--ink-4);
  }
  .drop {
    display: grid;
    place-items: center;
    height: 72px;
    border: 1px dashed var(--line-2);
    border-radius: 10px;
    cursor: pointer;
    font-weight: 700;
  }
  .drop:hover {
    background: var(--fill);
  }
  .drop.off {
    opacity: 0.45;
    cursor: default;
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 12px;
    height: min(640px, calc(100vh - 300px));
    min-height: 460px;
  }
  .mapwrap {
    position: relative;
    border-radius: 14px;
    overflow: hidden;
    background: #0a0c0f;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .tools {
    position: absolute;
    left: 10px;
    top: 10px;
    display: flex;
    gap: 6px;
  }
  .tools .on {
    background: var(--fill-3);
    color: var(--ink);
  }
  .legend.hide {
    display: none;
  }
  .legend {
    position: absolute;
    left: 10px;
    bottom: 10px;
    right: 10px;
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    pointer-events: none;
  }
  .side {
    display: grid;
    gap: 8px;
    align-content: start;
    overflow: auto;
    padding-right: 2px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .row.two > * {
    flex: 1;
    min-width: 0;
  }
  .seg {
    display: flex;
    background: var(--fill);
    border-radius: 11px;
    padding: 3px;
    gap: 2px;
  }
  .seg button {
    flex: 1;
    padding: 7px 8px;
    border-radius: 8px;
    font-weight: 700;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .seg button.on {
    background: var(--fill-3);
    color: var(--ink);
  }
  .seg button:disabled {
    opacity: 0.4;
  }
  .seg.mini button {
    padding: 4px 7px;
    font-size: 12px;
  }
  .xyz {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }
  .xyz.two {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .xyz label,
  .inl {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 9px;
    border-radius: 9px;
    background: var(--fill);
    min-width: 0;
    font-size: 13px;
  }
  .xyz i {
    font-style: normal;
    color: var(--ink-4);
    font-size: 11px;
  }
  .xyz input,
  .inl input {
    width: 100%;
    min-width: 0;
    background: none;
    border: 0;
    color: var(--ink);
    font-size: 13px;
    padding: 0;
  }
  .inl input {
    width: 56px;
    text-align: right;
  }
  .dim {
    opacity: 0.5;
  }
  .tg {
    display: flex;
    gap: 9px;
    align-items: flex-start;
    font-size: 13px;
    color: var(--ink-2);
    cursor: pointer;
  }
  .tg input {
    accent-color: var(--ac);
    margin-top: 2px;
  }
  .tg small {
    display: block;
    color: var(--ink-4);
    font-size: 11.5px;
  }
  .fl {
    display: grid;
    gap: 4px;
  }
  .input.sm {
    height: 32px;
    padding: 0 10px;
    font-size: 13px;
  }
  .kit {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .kit .n {
    width: 64px;
    flex: none;
  }
  .kitem {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    padding: 2px 4px 2px 2px;
    background: none;
    border: 1px solid transparent;
    border-radius: 6px;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .kitem:hover {
    border-color: var(--line);
  }
  .nm2 {
    display: grid;
    min-width: 0;
    line-height: 1.25;
  }
  .nm2 b {
    font-weight: 600;
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .id {
    font-family: var(--f-mono);
    font-size: 10.5px;
    font-weight: 400;
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .danger-t {
    color: var(--ink-3);
    justify-self: start;
  }
  .note {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    font-size: 13px;
    color: var(--ink-2);
    margin: 0;
  }
  .note.ok {
    color: var(--ok);
  }
  .note.warn {
    color: var(--warn);
  }
  .err {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--bad-soft);
    color: #ffb3b3;
    font-size: 13.5px;
  }
  .foot {
    display: flex;
    gap: 10px;
    align-items: center;
    flex-wrap: wrap;
    padding: 10px 12px;
    border-radius: 14px;
    background: var(--bg-2);
    border: 1px solid var(--line);
  }
  .foot .btn.primary {
    background: #ffc44d;
    color: #14110a;
  }
  .ask {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: grid;
    place-items: center;
    background: rgba(2, 2, 3, 0.6);
  }
  .box {
    width: min(460px, calc(100vw - 32px));
    padding: 18px;
    display: grid;
    gap: 10px;
  }
  .opt {
    display: grid;
    gap: 3px;
    text-align: left;
    padding: 12px;
    border-radius: 12px;
    background: var(--fill);
  }
  .opt:hover {
    background: var(--fill-2);
  }
  @media (max-width: 1000px) {
    .body {
      grid-template-columns: 1fr;
      height: auto;
    }
    .mapwrap {
      height: 420px;
    }
  }
</style>
