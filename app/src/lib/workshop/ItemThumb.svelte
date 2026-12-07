<script lang="ts">
  // Миниатюра вещи для карточки: кубики для головы, тела и питомцев, текстура для плащей и скинов,
  // силуэт для крыльев, частицы для аур, градиент для фонов, значок с ритмом для движений.
  import Icon from '../icons/Icon.svelte';
  import { untrack } from 'svelte';
  import type { Box } from './accessories';
  import { capeTexture, SCENES } from './texture';
  import { palette } from './palettes';
  import { skinUrl } from './skins';
  // живая карточка движения — WebGL2-манекен (одна на экран: под курсором или выбранная)
  import GlMannequin from './gl/GlMannequin.svelte';
  import GlThumb from './gl/GlThumb.svelte';
  import Aura from './Aura.svelte';
  import { inView } from './inView';
  import { type Clip } from './clip';
  import { loadModels, thumbOf, type VModel } from './vox';
  import { loadPets, type PetsBundle } from './pets';
  import { previewOf, SOLID } from './preview';
  import { petStill, rigOf, WING_D } from './gl/look';
  import { petBounds } from './gl/scene';
  import { cancelThumb, requestThumb } from './gl/thumbs';
  import { webgl2 } from './gl/GlMannequin.svelte';
  import { boxThumb, cached, cachedBoxThumb, cachedPoseThumb, enqueue, poseThumb, thumbPx, type PoseThumbArgs } from './thumbs';
  import { GRAFFITI_ATLAS, GRAFFITI_COLS, graffitiPos, type WItem } from './catalog';
  import { sceneStill } from '../backgrounds/still';
  import { sceneForWorkshop } from '../backgrounds/scenes';

  /** skin — скин игрока для превью движений; live — играть движение (наведение на карточку) */
  let { item, size = 72, skin = '/skins/explorer.png', slim = false, live = false, clip = null, model = null }: { item: WItem; size?: number; skin?: string; slim?: boolean; live?: boolean; clip?: Clip | null; model?: VModel | null } = $props();
  // Ленивая миниатюра (inView.ts): картинки моделей и поз, живая аура — только когда карточка рядом с экраном
  let seen = $state(false);
  // Фон: кадр живой сцены (lib/backgrounds), рисуется в простое и кэшируется; градиент — подложка до готовности
  let sceneImg = $state<string | null>(null);
  $effect(() => {
    if (item.slot !== 'scene' || !seen) return;
    let alive = true;
    void sceneStill(sceneForWorkshop(item.m).id, 240, 240).then((u) => alive && (sceneImg = u || null));
    return () => {
      alive = false;
    };
  });

  // Из чего рисовать — то же решение, что у примерки (preview.ts): питомец Bedrock, модель мода, коробки, SVG-крылья.
  // Страница не дала модель (Путь, Battle Pass, подарки, наборы) — берём сами из общего кэша loadModels/loadPets,
  // только когда карточка рядом с экраном: раньше там рисовались коробки вместо модели игры.
  let ownModels = $state<Record<string, VModel> | null>(null);
  let pets = $state<PetsBundle | null | undefined>(undefined);
  $effect(() => {
    if (!seen || !SOLID.has(item.slot)) return;
    const needPets = item.slot === 'pet', needModels = !model;
    untrack(() => {
      if (needModels && !ownModels) void loadModels().then((m) => (ownModels = m));
      if (needPets && pets === undefined) void loadPets().then((b) => (pets = b));
    });
  });
  // питомец ждёт pets.json: иначе на миг мелькнула бы старая воксельная модель вместо модели Bedrock
  const waiting = $derived(item.slot === 'pet' && pets === undefined);
  const src = $derived(waiting ? null : previewOf(item, model ? { [item.key]: model } : ownModels, webgl2() ? (pets ?? null) : null));
  const solidModel = $derived(src?.kind === 'model' ? src.model : null);

  // Миниатюра по модели мода (та же геометрия, что в игре) — рисуется в простое, пока показывается приближение
  let img = $state<string | null>(null);
  $effect(() => {
    // эффекты читают только пропсы, а состояние лишь пишут: иначе запись и чтение одного $state зацикливаются
    const m = solidModel;
    if (!m) return void (img = null);
    if (!seen) return;
    // через общую очередь миниатюр (thumbs.ts): по одной модели за простой, а не пачкой в одном кадре.
    // Размер — корзинами: панель выбранной вещи (56) и окно покупки (64) берут готовую картинку карточки (80),
    // а не кодируют PNG заново на каждый клик (замер 26.11: toDataURL — 60 мс на смену крыльев)
    const px = thumbPx(size);
    const key = `model|${item.key}|${px}`;
    const ready = cached(key);
    img = ready;
    if (ready) return;
    let alive = true;
    void enqueue(key, () => thumbOf(item.key, m, px)).then((u) => alive && (img = u)).catch(() => undefined);
    return () => (alive = false);
  });

  // Голова-манекен без лица, чтобы шляпы и очки читались
  const HEAD: Box = { x: 0, y: -4, z: 0, w: 8, h: 8, d: 8, c: '#5a5f6e' };
  // кубики рисуются в корзине размера (thumbPx), как и модели: одна картинка на карточку, панель и окно покупки
  const S = $derived(thumbPx(size));
  // основа под коробками (голова-манекен, торс) и кадр — по слоту, сами коробки — previewOf (как на манекене)
  const BASE: Record<string, { base: Box[]; k: number; dy: number }> = {
    hat: { base: [HEAD], k: 22, dy: 0.62 },
    hair: { base: [HEAD], k: 20, dy: 0.6 },
    face: { base: [HEAD], k: 16, dy: 0.62 },
    ears: { base: [HEAD], k: 22, dy: 0.66 },
    body: { base: [{ x: 0, y: 6, z: 0, w: 8, h: 12, d: 4, c: '#5a5f6e' }], k: 22, dy: 0.2 },
    pet: { base: [], k: 14, dy: 0.72 },
  };
  const boxes = $derived.by((): { list: Box[]; px: number; dy: number } | null => {
    if (src?.kind !== 'boxes') return null;
    const b = BASE[item.slot] ?? BASE.body;
    return { list: [...b.base, ...src.boxes], px: S / b.k, dy: b.dy };
  });
  // крылья без модели мода — та же SVG-форма, что на манекене (gl/look.ts WING_D), а не общий силуэт
  const wing = $derived(src?.kind === 'svgWings' ? { d: WING_D[src.shape], alpha: src.shape === 'insect' ? 0.7 : src.shape === 'crystal' ? 0.75 : 1, pal: palette(item.p, 'white') } : null);
  // движение (эмоция, танец) — последняя ветка разметки: всё, что не модель, не кубики и не текстура
  const isMove = $derived(!SOLID.has(item.slot) && !['skin', 'cape', 'scene', 'graffiti'].includes(item.slot) && !(item.slot === 'aura' && item.aura));

  // Граффити — клетка атласа мода 64 px; кратно 64 рисуется пиксель в пиксель, мельче — сглаженно
  const gpx = $derived(size >= 64 ? Math.floor(size / 64) * 64 : size);

  // Кубики и поза движения — картинкой, нарисованной один раз (thumbs.ts): без сотен 3D-граней в витрине
  let boxImg = $state<string | null>(null);
  $effect(() => {
    const b = boxes;
    if (!seen) return;
    if (!b) return;
    const key = item.key;
    const ready = cachedBoxThumb(key, S);
    boxImg = ready;
    if (ready) return;
    let alive = true;
    void boxThumb(key, b.list, b.px, b.dy, S).then((u) => alive && (boxImg = u)).catch(() => undefined);
    return () => (alive = false);
  });
  // Питомец Bedrock — та же модель, текстура и поза покоя, что в примерке и в игре: общий WebGL2-контекст миниатюр
  // (gl/thumbs.ts, кадр рисуется один раз и запоминается), питомец в середине карточки
  let petCanvas = $state<HTMLCanvasElement>();
  $effect(() => {
    const t = petCanvas, sp = src?.kind === 'bedrock' && pets ? pets.species[pets.pets[item.id].species] : null;
    if (!t || !sp || src?.kind !== 'bedrock') return;
    const scale = sp.scale ?? 0.6, fit = petBounds(rigOf(sp)).size * scale;
    requestThumb({
      key: 'pet|' + item.id,
      look: () => ({ slim: false, hideHat: false, parts: [], headBoxes: [], torsoBoxes: [], petBoxes: null, cape: false, pet: { rig: rigOf(sp), scale, fly: sp.kind !== 'ground' }, petVox: [], petFly: false, prop: null, fx: false, lod: 1, petOnly: true }),
      tex: { pet: src.tex },
      px: (S * 0.8) / Math.max(4, fit),
      yaw: -24,
      pitch: -8,
      petPose: petStill(sp),
      w: S,
      h: S,
      target: t,
    });
    return () => cancelThumb(t);
  });
  let poseImg = $state<string | null>(null);
  $effect(() => {
    if (!isMove || !seen) return;
    const a: PoseThumbArgs = { skin, slim, size: S, yaw: -20, id: item.id, sub: item.sub, clip, seek: item.pose };
    const ready = cachedPoseThumb(a);
    poseImg = ready;
    if (ready) return;
    let alive = true;
    void poseThumb(a).then((u) => alive && (poseImg = u)).catch(() => undefined);
    return () => (alive = false);
  });
</script>

<span class="th" use:inView={() => (seen = true)} style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {#if src?.kind === 'bedrock'}
    <canvas class="model" bind:this={petCanvas} style:width="{size}px" style:height="{size}px"></canvas>
  {:else if waiting}
    <!-- питомец: ждём pets.json (доли секунды) -->
  {:else if img}
    <img class="model" src={img} alt="" width={size} height={size} />
  {:else if boxes}
    <!-- пока картинка рисуется в простое — пусто (доли секунды), без 3D-граней -->
    {#if boxImg}<img class="model" src={boxImg} alt="" width={size} height={size} />{/if}
  {:else if item.slot === 'skin' && webgl2()}
    <!-- скин — объёмной фигурой общим рендером миниатюр в 2–3× (07.12: плоское лицо 8×8 выглядело мылом) -->
    <span class="skin3d">{#if seen}<GlThumb skin={skinUrl(item)} {slim} px={size / 29} yaw={-24} label={item.name} />{/if}</span>
  {:else if item.slot === 'skin'}
    <span class="skin" style:background-image="url({skinUrl(item)})" style:--s="{Math.max(1, Math.round(size / 8 / 1.6))}px"></span>
  {:else if item.slot === 'cape'}
    <span class="cape" style:background-image="url({item.tex ?? capeTexture(item.m, item.p)})" style:--s="{size / 18}px"></span>
  {:else if wing}
    <svg viewBox="0 0 210 74" class="wing" style:--w1={wing.pal[0]} style:--w2={wing.pal[1]} style:--wa={wing.alpha}>
      {#each [1, -1] as side (side)}
        <g transform="translate(105 2) scale({side} 1)">{#each wing.d as d (d)}<path {d} />{/each}</g>
      {/each}
    </svg>
  {:else if item.slot === 'aura' && item.aura}
    <!-- та же аура, что на персонаже: один кадр, при наведении — живая -->
    <span class="aura" style:--u="{size / 36}px"><i class="sil" aria-hidden="true"></i>{#if seen}<Aura spec={item.aura} width={size} height={size} unit={size / 36} still={!live} />{/if}</span>
  {:else if item.slot === 'graffiti'}
    <span class="graf" class:px={gpx % 64 === 0} style:width="{gpx}px" style:height="{gpx}px" style:background-image="url({GRAFFITI_ATLAS})" style:background-size="{GRAFFITI_COLS * 100}% {GRAFFITI_COLS * 100}%" style:background-position={graffitiPos(item.cell ?? 0)}></span>
  {:else if item.slot === 'scene'}
    <span class="scene" style:background={SCENES[item.m] ?? SCENES.studio}>{#if sceneImg}<img src={sceneImg} alt="" decoding="async" />{/if}</span>
  {:else}
    <span class="mv">
      <!-- Миниатюра — характерная поза движения (бриф: «миниатюра танца показывает его характерную позу»), при наведении — клип -->
      <!-- живой 3D-манекен — только у карточки под курсором или выбранной; остальные — картинка позы -->
      {#if live}
        <GlMannequin {skin} {slim} px={size / 36} yaw={-20} move={{ id: item.id, sub: item.sub }} {clip} label={item.name} />
      {:else if poseImg}
        <img class="pose" src={poseImg} alt="" width={size} height={size} />
      {/if}
      <i class="note"><Icon name={item.kind === 'dance' ? 'dance' : 'star'} size={12} /></i>
    </span>
  {/if}
</span>

<style>
  .th {
    position: relative;
    display: grid;
    place-items: center;
    perspective: 600px;
    overflow: hidden;
    flex: none;
  }
  .model {
    width: 100%;
    height: 100%;
    object-fit: contain;
    image-rendering: auto;
  }
  .pose {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .skin3d {
    display: grid;
    place-items: center;
    filter: drop-shadow(0 6px 10px rgba(0, 0, 0, 0.45));
  }
  .skin {
    width: calc(var(--s) * 8);
    height: calc(var(--s) * 8);
    background-size: calc(var(--s) * 64) calc(var(--s) * 64);
    background-position: calc(var(--s) * -8) calc(var(--s) * -8);
    image-rendering: pixelated;
    border-radius: 4px;
    box-shadow: 0 6px 16px rgba(0, 0, 0, 0.4);
  }
  .cape {
    width: calc(var(--s) * 10);
    height: calc(var(--s) * 16);
    background-size: calc(var(--s) * 64) calc(var(--s) * 32);
    background-position: calc(var(--s) * -1) calc(var(--s) * -1);
    image-rendering: pixelated;
    box-shadow: 0 6px 16px rgba(0, 0, 0, 0.4);
  }
  .wing {
    width: 92%;
    height: auto;
  }
  .wing path {
    fill: var(--w1);
    fill-opacity: var(--wa, 1);
    stroke: var(--w2);
    stroke-width: 1.6;
    stroke-linejoin: round;
  }
  canvas.model {
    display: block;
  }
  .aura {
    position: absolute;
    inset: 0;
  }
  /* силуэт героя — чтобы было видно, где частицы относительно персонажа */
  .sil {
    position: absolute;
    left: 50%;
    bottom: 0;
    width: calc(var(--u) * 8);
    height: calc(var(--u) * 32);
    margin-left: calc(var(--u) * -4);
    background:
      linear-gradient(rgba(255, 255, 255, 0.07), rgba(255, 255, 255, 0.07)) 0 0 / 100% 25% no-repeat,
      linear-gradient(rgba(255, 255, 255, 0.05), rgba(255, 255, 255, 0.05)) 0 100% / 100% 75% no-repeat;
    border-radius: 2px;
    box-shadow:
      calc(var(--u) * -4) calc(var(--u) * 2) 0 calc(var(--u) * -2) rgba(255, 255, 255, 0.04),
      calc(var(--u) * 4) calc(var(--u) * 2) 0 calc(var(--u) * -2) rgba(255, 255, 255, 0.04);
  }

  .graf {
    background-repeat: no-repeat;
  }
  .graf.px {
    image-rendering: pixelated;
  }
  .scene {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  .scene img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .mv {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: end center;
    padding-bottom: 4px;
  }
  .note {
    position: absolute;
    left: -2px;
    top: 2px;
    color: var(--rc, var(--ac));
    filter: drop-shadow(0 0 6px color-mix(in srgb, var(--rc, var(--ac)) 60%, transparent));
  }
</style>
