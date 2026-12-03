<script lang="ts">
  // Манекен Мастерской: персонаж на CSS 3D (развёртка lib/character/skin.ts) с вещами — шляпа, причёска, лицо,
  // уши, тело, плащ, крылья, питомец, аура — и превью эмоций и танцев (dances.css). Отдельно от общего
  // Character.svelte, чтобы не трогать главную: тот же принцип, свои слоты под вещи.
  import './dances.css';
  import { CAPE, PARTS, faceTransform, faces, type Cuboid } from '../character/skin';
  import Voxels from './Voxels.svelte';
  import Pet3D from './Pet3D.svelte';
  import { loadPets } from './pets';
  import VoxPart from './VoxPart.svelte';
  import { lodFor, voxCount, type VModel, type VPart } from './vox';
  import Aura from './Aura.svelte';
  import PropPart from './PropPart.svelte';
  import PropFx from './PropFx.svelte';
  import { loadWearFx, wearLayers, type WearFx } from './wearFx';
  import { rarest, rarityLayer } from './rarityFx';
  import { loadProps, propFor, propScale, summonAt, type PropsFile } from './props';
  import FlexBody from './FlexBody.svelte';
  import { isFlexClip, poseCss, seam } from './flex';
  import { bodyBoxes, capeExtras, earBoxes, faceBoxes, hairBoxes, hatBoxes, petBoxes, RANK, wingExtras, wingShape, withRarity, type Box } from './accessories';
  import { familyOf, type Family } from './dances';
  import { blendPose, clipTime, cssOf, sample, turnsOf, unturn, type Bone, type Clip, type Pose } from './clip';
  import { palette } from './palettes';
  import type { WItem } from './catalog';
  import SkinPlusLayer, { type SkinPlusView } from '../skins/SkinPlusLayer.svelte';

  let {
    skin,
    slim = false,
    px = 12,
    yaw = -24,
    pitch = 0,
    items = {},
    models = null,
    cape = null,
    capeItem = null,
    move = null,
    still = false,
    clip = null,
    rate = 1,
    paused = false,
    seek = null,
    fx = true,
    ghost = false,
    skinplus = null,
    label = 'Персонаж в Мастерской',
  }: {
    skin: string;
    slim?: boolean;
    px?: number;
    yaw?: number;
    pitch?: number;
    /** Надетые вещи по слотам (hat, hair, face, ears, body, wings, pet, aura) */
    items?: Partial<Record<string, WItem | null>>;
    /** Воксельные модели мода (models.json): у вещи с моделью рисуется она — как в игре */
    models?: Record<string, VModel> | null;
    /** Текстура плаща 64×32 */
    cape?: string | null;
    /** Вещь-плащ — для деталей её редкости (воротник, застёжки, подол) */
    capeItem?: WItem | null;
    /** Эмоция или танец для превью */
    move?: { id: string; sub: string } | null;
    still?: boolean;
    /** Настоящий клип движения из мода Nexus: если есть, играет он, а не похожая CSS-хореография */
    clip?: Clip | null;
    /** Скорость превью движения (0.5 — замедление) */
    rate?: number;
    /** Пауза превью */
    paused?: boolean;
    /** Кадр движения 0..1 (шкала времени; характерная поза для миниатюры) — ставит паузу на этом кадре */
    seek?: number | null;
    /** false — без эффектов: без ауры и свечения */
    fx?: boolean;
    /** Только вещь: персонаж полупрозрачный, видна сама вещь */
    ghost?: boolean;
    /** VORDA Skin+: причёска, аксессуары, форма тела и лицо с морганием (вкладка «Скины») */
    skinplus?: SkinPlusView | null;
    label?: string;
  } = $props();

  /** Объёмная причёска закрывает «шапку» скина — второй слой головы не рисуется, как в игре */
  const hideHat = $derived(!!skinplus?.sel.hair);
  const fam = $derived<Family>(move ? familyOf(move.id, move.sub) : 'idle');

  // Клип мода: кости двигаются по ключам Bedrock (те же, что в игре). Пауза, скорость, перемотка — свои часы.
  const BONE_EL: [Bone, string][] = [['head', '.mq-head'], ['rightArm', '.mq-armR'], ['leftArm', '.mq-armL'], ['rightLeg', '.mq-legR'], ['leftLeg', '.mq-legL']];
  // Выход из движения как в игре: доигрывается концовка (sections.outro), потом поза плавно возвращается за 0,36 с
  let exitRaf = 0;
  // показанная поза (углы к ближайшему от нуля): новое движение входит из неё, а не прыжком в стойку на кадр
  let shown: Pose | null = null;
  /** Гибкое тело на экране: включается клипом гибкого рига и держится, пока доигрывается выход из него */
  let flexLive = $state(false);
  $effect(() => {
    const el = root;
    const c = clip;
    if (!el || !c) return;
    cancelAnimationFrame(exitRaf);
    el.classList.remove('exit');
    // Риг как в игре (мод: NexusEmoteMixin + core/Pose): root — весь корень вокруг таза; waist — верх целиком
    // от таза, ноги остаются на месте (у них только поворот waist вокруг вертикали); body — только туловище
    // от шеи; голова, руки и ноги — свои суставы, порядок осей x → y → z. Вход в клип — плавно за 0,28 с.
    // суставы ищутся заново, если обычного тела ещё нет на экране (после гибкого клипа оно появляется кадром позже)
    let breath: HTMLElement | null, upper: HTMLElement | null, torsoEl: HTMLElement | null, hips: HTMLElement | null;
    let parts: (readonly [Bone, HTMLElement | null])[] = [];
    const find = () => {
      breath = el.querySelector<HTMLElement>('.mq-breath');
      upper = el.querySelector<HTMLElement>('.mq-body');
      torsoEl = el.querySelector<HTMLElement>('.mq-torso');
      hips = el.querySelector<HTMLElement>('.mq-hips');
      parts = BONE_EL.map(([b, sel]) => [b, el.querySelector<HTMLElement>(sel)] as const);
    };
    find();
    const ease = (x: number) => x * x * x * (x * (x * 6 - 15) + 10); // smootherstep, как Moves в моде
    const scale = (p: { r: [number, number, number]; p: [number, number, number] } | undefined, w: number) =>
      p ? { r: p.r.map((v) => v * w) as [number, number, number], p: p.p.map((v) => v * w) as [number, number, number] } : undefined;
    let at = 0;
    const born = performance.now();
    const flex = isFlexClip(c);
    // целые обороты долой: вход и выход с весом идут кратчайшим путём, а не крутят фигуру на 360° (clip.ts turnsOf)
    const turns = turnsOf(c);
    // вход — из показанной позы и между ригами (гибкий ↔ обычный): кости одни и те же по имени, лишние идут от стойки
    let entry = shown;
    flexLive = flex;
    // кости гибкого тела появляются после этого эффекта — ищем их при первом кадре, где они уже есть
    let fbEls: [string, HTMLElement][] = [];
    const applyFlex = (t: number, w: number) => {
      if (!fbEls.length) fbEls = [...el.querySelectorAll<HTMLElement>('[data-fb]')].map((n) => [n.dataset.fb!, n]);
      const b = blendPose(entry, unturn(sample(c, t), turns), w); // вес уже в позе (clip.ts blendPose)
      shown = b.shown;
      const css = poseCss(b.pose, px, slim);
      for (const [k, n] of fbEls) if (css[k]) n.style.transform = css[k];
    };
    const apply = (t: number, w = 1) => {
      at = t;
      // предмет танца: призыв (вырастает с перелётом и делает обороты) и окно показа по клипу (props.ts)
      if (propTurns >= 0) {
        const [ss, rr] = summonAt(propTurns, still || paused || seek !== null ? 9 : (performance.now() - born) / 1000);
        el.style.setProperty('--prop-s', String(ss * (propShow ? propScale(propShow, t) : 1)));
        el.style.setProperty('--prop-r', rr.toFixed(1) + 'deg');
      }
      if (flex) return applyFlex(t, w);
      if (!upper || !upper.isConnected) find();
      const b = blendPose(entry, unturn(sample(c, t), turns), w);
      const pose = b.pose;
      shown = b.shown;
      w = 1; // вес уже в позе (blendPose)
      const root = scale(pose.root, w), waist = scale(pose.waist, w), body = scale(pose.body, w);
      if (breath) breath.style.transform = root ? cssOf(root, px) : '';
      if (upper) upper.style.transform = waist ? cssOf(waist, px) : '';
      // поворот waist вокруг вертикали уносит и ноги; знак Y отражён, как в cssOf (лицо модели смотрит в −z)
      if (hips) hips.style.transform = `translate3d(0,${20 * px}px,0)` + (waist ? ` rotateY(${-waist.r[1]}deg)` : '');
      if (torsoEl) torsoEl.style.transform = body ? cssOf(body, px) : '';
      for (const [b, node] of parts) {
        if (!node) continue;
        const own = scale(pose[b], w);
        node.style.transform = own ? cssOf(own, px) : '';
      }
    };
    let raf = 0;
    // выбранное движение играет всегда — и на слабом ПК, и при «меньше движения» (это просмотр по клику, а не фон);
    // still глушит только фоновое дыхание и CSS-хореографию. Раньше на data-gfx="low" танец стоял одной позой (26.11)
    if (seek !== null || paused) {
      const t0 = seek !== null ? seek * c.len : 0;
      apply(t0);
      // гибкое тело появляется кадром позже — поставить позу ещё раз, когда его кости уже на экране
      if (flex) raf = requestAnimationFrame(() => apply(t0));
    } else {
      let last = performance.now(), elapsed = 0;
      const tick = (now: number) => {
        elapsed += ((now - last) / 1000) * rate;
        last = now;
        apply(clipTime(c, elapsed), ease(Math.min(1, elapsed / 0.28)));
        raf = requestAnimationFrame(tick);
      };
      raf = requestAnimationFrame(tick);
    }
    const reset = () => {
      shown = null;
      if (flex) flexLive = false;
      for (const n of [breath, upper, torsoEl, ...parts.map((x) => x[1])]) if (n) n.style.transform = '';
      if (hips) hips.style.transform = `translate3d(0,${20 * px}px,0)`;
      el.classList.remove('exit');
    };
    return () => {
      cancelAnimationFrame(raf);
      if (seek !== null || paused || !el.isConnected) return reset();
      const out = c.sec?.outro;
      const from = out && at < out[0] ? out[0] : null;
      const outLen = from !== null && out ? out[1] - out[0] : 0;
      const hold = from !== null && out ? out[1] : at;
      const t0 = performance.now();
      entry = null; // выход — из текущей позы в стойку
      el.classList.add('exit');
      const step = (now: number) => {
        const e = ((now - t0) / 1000) * rate;
        if (e < outLen) apply((from ?? 0) + e);
        else {
          const w = 1 - ease(Math.min(1, (e - outLen) / 0.36));
          apply(hold, w);
          if (w <= 0) return reset();
        }
        exitRaf = requestAnimationFrame(step);
      };
      exitRaf = requestAnimationFrame(step);
    };
  });

  // Управление анимациями через Web Animations: скорость, пауза, перемотка по шкале (бриф: замедление, пауза, таймлайн)
  // getAnimations({ subtree }) пересчитывает стили всего манекена — зовём его, только когда есть что менять:
  // замедление, пауза, перемотка, или их нужно снять. Обычное проигрывание обходится без него.
  let root = $state<HTMLElement>();
  // питомец — всегда сбоку от фигуры (28.11: «пролетает сквозь персонажа»): он вне 3D-сцены фигуры и рисуется поверх
  // неё, поэтому любое наложение выглядит как проход насквозь. После появления и поворота — сдвиг вправо, пока левый
  // край питомца не уйдёт за правый край манекена (+6 px).
  let petDx = $state(0);
  $effect(() => {
    void items.pet, px, yaw;
    const el = root;
    if (!el || !items.pet) return void (petDx = 0);
    // grow: повторные замеры только отодвигают (анимация питомца гуляет) — без дрожи туда-сюда
    const measure = (grow: boolean) => {
      const pet = el.querySelector('.mq-pet');
      if (!pet) return;
      let left = Infinity;
      for (const e of pet.querySelectorAll('*')) {
        if (e.childElementCount) continue;
        const r = e.getBoundingClientRect();
        if (r.width >= 0.5 && r.height >= 0.5) left = Math.min(left, r.left);
      }
      if (left === Infinity) return;
      const need = el.getBoundingClientRect().right + 6 - left;
      if (!grow || need > 0) petDx = Math.max(0, Math.round(petDx + need));
    };
    let raf = requestAnimationFrame(() => (raf = requestAnimationFrame(() => measure(false))));
    const id = setInterval(() => measure(true), 1000);
    return () => {
      cancelAnimationFrame(raf);
      clearInterval(id);
    };
  });
  let tuned = false;
  $effect(() => {
    void fam, still;
    const need = rate !== 1 || paused || seek !== null;
    if (!root || still || (!need && !tuned)) return;
    tuned = need;
    const el = root;
    const r = rate, pause = paused, at = seek;
    const raf = requestAnimationFrame(() => {
      for (const a of el.getAnimations({ subtree: true })) {
        a.playbackRate = r;
        if (pause || at !== null) {
          a.pause();
          const d = Number(a.effect?.getTiming().duration) || 0;
          if (at !== null && d) a.currentTime = at * d;
        } else if (a.playState === 'paused') a.play();
      }
    });
    return () => cancelAnimationFrame(raf);
  });

  const ARM_W = $derived(slim ? 3 : 4);
  function part(k: keyof typeof PARTS) {
    const p = PARTS[k];
    if (!slim || (k !== 'armR' && k !== 'armL')) return p;
    return { base: { ...p.base, w: 3 }, over: { ...p.over, w: 3 } };
  }
  const J = $derived({
    head: { x: 0, y: 8, oy: -8 },
    body: { x: 0, y: 8, oy: 0 },
    armR: { x: -5, y: 10, oy: -2, ox: -(ARM_W / 2 - 1) },
    armL: { x: 5, y: 10, oy: -2, ox: ARM_W / 2 - 1 },
    legR: { x: -2, y: 20, oy: 0 },
    legL: { x: 2, y: 20, oy: 0 },
  });

  function cub(c: Cuboid, tex: number, texH = tex) {
    return faces(c).map((f) => ({
      name: f.name,
      style: `width:${f.fw * px}px;height:${f.fh * px}px;left:${((c.w - f.fw) * px) / 2}px;top:${((c.h - f.fh) * px) / 2}px;transform:${faceTransform(f.name, c, px)}${seam(f.fw * px, f.fh * px)};background-size:${tex * px}px ${texH * px}px;background-position:${-f.tu * px}px ${-f.tv * px}px`,
    }));
  }
  const parts = $derived(
    (Object.keys(PARTS) as (keyof typeof PARTS)[]).map((k) => {
      const p = part(k);
      return { k, j: J[k], c: p.base as Cuboid, base: cub(p.base, 64), over: cub(p.over, 64) };
    }),
  );
  type PartView = (typeof parts)[number];
  const UPPER = new Set(['head', 'armR', 'armL']);
  const rootParts = $derived(parts.filter((p) => !UPPER.has(p.k)));
  const upperParts = $derived(parts.filter((p) => UPPER.has(p.k)));
  const capeFaces = $derived(cape ? cub(CAPE, 64, 32) : []);

  // Вещь с моделью мода рисуется моделью (как в игре), без модели — процедурным приближением.
  const modelOf = (it: WItem | null | undefined) => (it && models ? (models[it.key] ?? null) : null);
  const proc = (slot: string) => {
    const it = items[slot];
    return it && !modelOf(it) ? it : null;
  };
  type VP = { part: VPart; offset: [number, number, number]; mirror?: boolean; k: string; sx?: number };
  // Сдвиги от суставов манекена до точек крепления костей Minecraft (в пикселях скина, экранные оси)
  const vox = $derived.by(() => {
    const out: Record<string, VP[]> = { head: [], body: [], armR: [], armL: [], legR: [], legL: [], pet: [] };
    for (const it of Object.values(items)) {
      const m = modelOf(it);
      if (!m || !it) continue;
      m.parts.forEach((part, n) => {
        const k = `${it.key}#${n}`;
        if (part.bone === 'head') out.head.push({ part, offset: [0, 0, 0], k });
        else if (part.bone === 'body') out.body.push({ part, offset: [0, 6, 0], k });
        else if (part.bone === 'arm') {
          // Рукава в моделях мода отцентрованы по оси руки, а сустав манекена — точка плеча Minecraft: ось руки
          // от неё на 1 пиксель наружу (у узких — на 0,5). Без сдвига рукав уезжал внутрь, под свитер, и снаружи
          // торчала рубашка скина (22.11, «свитер не сидит»). Узкие руки — рукав уже по ширине руки (3 из 4).
          const ax = ARM_W / 2 - 1, sx = slim ? 0.75 : 1;
          out.armR.push({ part, offset: [-ax, 0, 0], k, sx });
          out.armL.push({ part, offset: [ax, 0, 0], mirror: true, k, sx });
        } else if (part.bone === 'leg') {
          out.legR.push({ part, offset: [0.1, 0, 0], k });
          out.legL.push({ part, offset: [-0.1, 0, 0], mirror: true, k });
        } else if (part.bone === 'pet') out.pet.push({ part, offset: [0, 0, 0], k });
      });
    }
    return out;
  });
  // Детализация по сумме вокселей надетого (vox.ts lodFor): много тяжёлых вещей — воксели крупнее, граней в разы меньше
  const lod = $derived(lodFor(Object.values(items).reduce((s, it) => s + (modelOf(it) ? voxCount(modelOf(it)!) : 0), 0)));
  const JOINT: Record<string, string> = { head: 'head', body: 'body', armR: 'armR', armL: 'armL', legR: 'legR', legL: 'legL' };
  const headBoxes = $derived<Box[]>([
    ...(proc('hair') ? hairBoxes(proc('hair')!.m, proc('hair')!.p) : []),
    ...(proc('ears') ? withRarity(earBoxes(proc('ears')!.m, proc('ears')!.p), proc('ears')!.rarity, proc('ears')!.p, 'grey') : []),
    ...(proc('face') ? withRarity(faceBoxes(proc('face')!.m, proc('face')!.p), proc('face')!.rarity, proc('face')!.p, 'black') : []),
    ...(proc('hat') ? withRarity(hatBoxes(proc('hat')!.m, proc('hat')!.p), proc('hat')!.rarity, proc('hat')!.p) : []),
  ]);
  const torso = $derived<Box[]>([
    ...(proc('body') ? withRarity(bodyBoxes(proc('body')!.m, proc('body')!.p, proc('body')!.sub), proc('body')!.rarity, proc('body')!.p) : []),
    ...(cape && capeItem ? capeExtras(capeItem.rarity, capeItem.p, capeItem.m) : []),
    ...(proc('wings') ? wingExtras(proc('wings')!.rarity, proc('wings')!.p) : []),
  ]);
  // Питомцы с моделью Bedrock (public/nexus/pets/pets.json) рисует Pet3D; остальные — по-старому
  let petIds = $state<Set<string> | null>(null);
  $effect(() => { if (items.pet && !petIds) loadPets().then((b) => (petIds = new Set(Object.keys(b?.pets ?? {})))); });
  const pet = $derived(proc('pet') && items.pet ? withRarity(petBoxes(items.pet.m, items.pet.p, items.pet.sub === 'flying' || items.pet.sub === 'spirits'), items.pet.rarity, items.pet.p, 'ginger') : null);
  const wings = $derived(proc('wings') && items.wings ? { shape: wingShape(items.wings.m, items.wings.sub), pal: palette(items.wings.p, 'white'), small: items.wings.small, rank: RANK[items.wings.rarity] ?? 1 } : null);
  const aura = $derived(items.aura?.aura ?? null);
  // Предмет танца (микрофон, катана, гитара…; сессия cosmetics-fx): props.json — те же модели, что NexusPropLayer в игре
  let propsF = $state<PropsFile | null>(null);
  $effect(() => {
    if (move || clip) void loadProps().then((f) => (propsF = f));
  });
  const prop = $derived(propFor(propsF, move?.id));
  // Лёгкие эффекты надетых вещей (cosmetic-fx.json — те же, что в игре): искры шляпы, лепестки плаща, ноты наушников…
  let wearF = $state<Record<string, WearFx> | null>(null);
  $effect(() => {
    if (fx && Object.keys(items).length) void loadWearFx().then((f) => (wearF = f ?? {}));
  });
  const wearOwn = $derived(wearF ? wearLayers(Object.values(items).flatMap((it) => (it && it.slot !== 'aura' && wearF![it.key] ? [wearF![it.key]] : []))) : []);
  // Язык редкостей (cosmetics-hd): самая редкая надетая вещь от эпической даёт свои искры, как в игре (core/Rarity).
  // В моде они входят в тот же лимит четырёх слоёв эффектов вещей — здесь так же.
  const rarityFxLayer = $derived.by(() => {
    const r = rarest(items);
    return r ? rarityLayer(r.tier, r.slot) : null;
  });
  const wearFx = $derived(rarityFxLayer && wearOwn.length < 4 ? [...wearOwn, rarityFxLayer] : wearOwn);
  /** окно «когда в руке» — обычная переменная: клип читает её в кадре, не перезапуская свой эффект */
  let propShow: [number, number] | null = null;
  /** обороты призыва (−1 — предмета нет) */
  let propTurns = -1;
  $effect(() => {
    propShow = prop?.show ?? null;
    propTurns = prop ? (prop.model.fx?.summon?.turns ?? 0) : -1;
    if (!prop) for (const k of ['--prop-s', '--prop-r']) root?.style.removeProperty(k);
  });
  const propOn = (k: string) => !!prop && (prop.model.at === 'B' || (prop.model.at === 'R' && k === 'armR') || (prop.model.at === 'L' && k === 'armL'));
  /** сдвиг от плеча к оси руки, как translate в NexusPropLayer (узкие руки — на полпикселя) */
  const armX = (k: string) => (k === 'armR' ? -1 + (slim ? 0.5 : 0) : 1 - (slim ? 0.5 : 0));
  // Перед персонажа — к зрителю, когда |yaw| < 90°: тогда крылья за спиной, иначе — поверх
</script>

{#snippet wingPath(shape: string)}                      
                        {#if shape === 'membrane'}
                          <path d="M0 8 L100 0 L92 22 L80 18 L74 40 L60 32 L50 56 L36 42 L22 64 L0 30 Z" />
                        {:else if shape === 'insect'}
                          <path d="M0 20 C30 -10 95 -6 96 22 C96 40 60 42 0 34 Z" /><path class="lo" d="M0 36 C30 40 70 50 62 68 C50 76 14 60 0 44 Z" />
                        {:else if shape === 'tech'}
                          <path d="M0 10 H96 V20 H80 V30 H64 V40 H44 V50 H24 V60 H0 Z" />
                        {:else if shape === 'crystal'}
                          <path d="M0 18 L40 0 L100 6 L70 22 L90 34 L50 40 L62 60 L0 40 Z" />
                        {:else}
                          <path d="M0 14 C40 -6 90 0 100 10 L84 20 L94 28 L74 34 L84 44 L60 46 L66 58 L36 54 L0 42 Z" />
                        {/if}
                      {/snippet}

{#snippet torsoAcc()}
        {#if prop?.model.at === 'T' && propsF}<PropPart model={prop.model} file={propsF} {px} />{/if}
        {#if torso.length}<span class="mq-acc"><Voxels boxes={torso} {px} {fx} /></span>{/if}
        {#if cape}
          <span class="mq-capej" style:transform="translate3d(0,0,{-2.5 * px}px)">
            <span class="mq-cape">
              <span class="mq-cub" style:width="{10 * px}px" style:height="{16 * px}px" style:transform="translate3d({-5 * px}px,0,0) rotateY(180deg)">
                {#each capeFaces as f (f.name)}<span class="mq-face" style="{f.style};background-image:url({cape})"></span>{/each}
              </span>
            </span>
          </span>
        {/if}
        {#if wings}
          <span class="mq-wings w-{wings.shape}" class:small={wings.small} style:transform="translate3d(0,{2 * px}px,{-2.6 * px}px)" style:--w1={wings.pal[0]} style:--w2={wings.pal[1]} style:--w3={wings.pal[2]}>
            {#each ['l', 'r'] as side (side)}
              <span class="mq-wing {side}">
                <svg viewBox="0 0 100 70" preserveAspectRatio="none">{@render wingPath(wings.shape)}</svg>
                {#if wings.rank >= 3}<svg class="lay2" viewBox="0 0 100 70" preserveAspectRatio="none">{@render wingPath(wings.shape)}</svg>{/if}
              </span>
            {/each}
          </span>
        {/if}
{/snippet}

{#snippet gripAcc(k: 'armR' | 'armL')}
  <!-- кисть гибкой руки: начало предмета на 8 px выше кисти, как в FlexRig мода -->
  {#if propOn(k) && propsF}<PropPart model={prop!.model} file={propsF} {px} offset={[0, -8, 0]} mirror={k === 'armL' && prop!.model.at === 'B'} hand={k === 'armL' ? 'l' : 'r'} />{/if}
{/snippet}

{#snippet headAcc()}
  {#if prop?.model.at === 'H' && propsF}<PropPart model={prop.model} file={propsF} {px} />{/if}
  {#if skinplus}<SkinPlusLayer view={skinplus} at="head" {px} />{/if}
  {#if headBoxes.length}<span class="mq-acc mq-hat"><Voxels boxes={headBoxes} {px} {fx} /></span>{/if}
  {#each vox.head as v (v.k)}<VoxPart part={v.part} {px} offset={v.offset} mirror={v.mirror} sx={v.sx} {lod} {fx} anim={!still || v.k.startsWith('wings:')} />{/each}
{/snippet}

{#snippet chestAcc()}
  {#if skinplus}<SkinPlusLayer view={skinplus} at="chest" {px} />{/if}
  {@render torsoAcc()}
  {#each vox.body as v (v.k)}<VoxPart part={v.part} {px} offset={v.offset} mirror={v.mirror} sx={v.sx} {lod} {fx} anim={!still || v.k.startsWith('wings:')} />{/each}
{/snippet}

{#snippet limbAcc(k: 'armR' | 'armL' | 'legR' | 'legL')}
  {#if skinplus}<SkinPlusLayer view={skinplus} at={k} {px} />{/if}
  {#each vox[k] as v (v.k)}<VoxPart part={v.part} {px} offset={v.offset} mirror={v.mirror} sx={v.sx} {lod} {fx} anim={!still || v.k.startsWith('wings:')} />{/each}
{/snippet}

{#snippet limb(p: PartView, x: number, y: number)}
  <span class="mq-joint j-{p.k}" style:transform="translate3d({x * px}px,{y * px}px,0)">
    <span class="mq-anim mq-{p.k}">
      {#snippet cube()}
        <span class="mq-cub" style:width="{p.c.w * px}px" style:height="{p.c.h * px}px" style:transform="translate3d({(-p.c.w / 2 + ('ox' in p.j ? p.j.ox : 0)) * px}px,{p.j.oy * px}px,0)">
          {#each p.base as f (f.name)}<span class="mq-face sk" style={f.style}></span>{/each}
          <span class="mq-over" class:nohat={p.k === 'head' && hideHat}>
            {#each p.over as f (f.name)}<span class="mq-face sk" style={f.style}></span>{/each}
          </span>
        </span>
      {/snippet}
      {#if p.k !== 'body'}{@render cube()}{/if}
      {#if skinplus && p.k !== 'body'}<SkinPlusLayer view={skinplus} at={p.k === 'head' ? 'head' : (p.k as 'armR' | 'armL' | 'legR' | 'legL')} {px} />{/if}
      {#if p.k === 'head' && headBoxes.length}<span class="mq-acc mq-hat"><Voxels boxes={headBoxes} {px} {fx} /></span>{/if}
      {#each vox[JOINT[p.k]] ?? [] as v (v.k)}<VoxPart part={v.part} {px} offset={v.offset} mirror={v.mirror} sx={v.sx} {lod} {fx} anim={!still || v.k.startsWith('wings:')} />{/each}
      {#if (p.k === 'armR' || p.k === 'armL') && propOn(p.k) && propsF}<PropPart model={prop!.model} file={propsF} {px} offset={[armX(p.k), 0, 0]} mirror={p.k === 'armL' && prop!.model.at === 'B'} hand={p.k === 'armL' ? 'l' : 'r'} />{/if}
      {#if p.k === 'head' && prop?.model.at === 'H' && propsF}<PropPart model={prop.model} file={propsF} {px} />{/if}
      {#if p.k === 'body'}
        <!-- кость body в игре крутит только туловище (и всё, что на нём), голова и руки от неё не зависят -->
        <span class="mq-torso">
        {@render cube()}
        {#if skinplus}<SkinPlusLayer view={skinplus} at="chest" {px} />{/if}
        {@render torsoAcc()}
        </span>
        <!-- голова и руки — от шеи и плеч; их уносит только waist (наклон верха от таза) -->
        {#each upperParts as u (u.k)}{@render limb(u, u.j.x, u.j.y - 8)}{/each}
      {/if}
    </span>
  </span>
{/snippet}

<div class="mq" class:still class:ghost class:clip={!!clip} bind:this={root} style:--px="{px}px" style:--skin={`url("${skin}")`} style:width="{16 * px}px" style:height="{32 * px}px" role="img" aria-label={label}>
  <span class="mq-shadow" aria-hidden="true"></span>
  {#if prop?.model.fx && root && clip && !paused && seek === null && fx}<PropFx {root} fx={prop.model.fx} {px} />{/if}
  {#if (aura || wearFx.length) && fx}<Aura spec={aura} extra={wearFx} width={34 * px} height={38 * px} unit={px} {still} {yaw} energy={clip && !paused ? 1 : 0} />{/if}
  <span class="mq-fig d-{fam}" style:transform="rotateX({pitch}deg) rotateY({yaw}deg)" aria-hidden="true">
    <span class="mq-breath">
      {#if flexLive}
        <!-- клип гибкого рига: тело из 15 частей, локти, колени, кисти-варежки (как NexusFlexLayer в игре) -->
        <FlexBody {skin} {slim} {px} {hideHat} head={headAcc} chest={chestAcc} limb={limbAcc} grip={gripAcc} />
      {:else}
      {#each rootParts.filter((p) => p.k === 'body') as p (p.k)}{@render limb(p, p.j.x, p.j.y)}{/each}
      <!-- таз: ноги крепятся к нему; поворот waist вокруг вертикали поворачивает и их, наклон — нет -->
      <span class="mq-hips" style:transform="translate3d(0,{20 * px}px,0)">
        {#each rootParts.filter((p) => p.k !== 'body') as p (p.k)}{@render limb(p, p.j.x, 0)}{/each}
      </span>
      {/if}
    </span>
  </span>
  {#if items.pet && petIds?.has(items.pet.id)}
    <!-- питомец Nexus: модель и анимации Bedrock, как в игре (Pet3D, mod/art/pets) -->
    <span class="mq-pet" style:--pet-dx="{petDx}px" style:transform="rotateY({yaw - 30}deg)" aria-hidden="true">
      <Pet3D id={items.pet.id} {px} happy={!!move && move.id !== 'walk' && !paused} walking={move?.id === 'walk' && !paused} walkYaw={30} {still} />
    </span>
  {:else if vox.pet.length}
    <span class="mq-pet" style:--pet-dx="{petDx}px" class:fly={items.pet?.sub !== 'ground'} style:transform="rotateY({yaw - 30}deg)" aria-hidden="true">
      {#each vox.pet as v (v.k)}<VoxPart part={v.part} px={px * 0.75} offset={v.offset} {fx} />{/each}
    </span>
  {:else if pet && items.pet}
    <span class="mq-pet" style:--pet-dx="{petDx}px" class:fly={items.pet.sub !== 'ground'} style:transform="rotateY({yaw - 30}deg)" aria-hidden="true">
      <Voxels boxes={pet} px={px * 0.75} {fx} />
    </span>
  {/if}
</div>

<style>
  .nohat {
    display: none;
  }
  .mq {
    position: relative;
    display: block;
    perspective: 1400px;
  }
  .mq-shadow {
    position: absolute;
    left: 50%;
    bottom: calc(var(--px) * -1);
    width: calc(var(--px) * 14);
    height: calc(var(--px) * 3);
    margin-left: calc(var(--px) * -7);
    border-radius: 50%;
    background: radial-gradient(closest-side, rgba(0, 0, 0, 0.55), transparent);
  }
  .mq-fig {
    position: absolute;
    inset: 0;
    transform-style: preserve-3d;
    transition: transform 0.5s var(--ease);
  }
  .mq-breath,
  .mq-hips,
  .mq-torso,
  .mq-joint,
  .mq-anim,
  .mq-cub,
  .mq-over,
  .mq-acc,
  .mq-capej,
  .mq-cape,
  .mq-wings {
    position: absolute;
    transform-style: preserve-3d;
  }
  .mq-breath {
    inset: 0;
  }
  .mq-joint {
    left: 50%;
    top: 0;
  }
  .mq-cub,
  .mq-acc {
    left: 0;
    top: 0;
  }
  .mq-over {
    inset: 0;
    transform: scale3d(1.125, 1.07, 1.25);
  }
  .j-head .mq-over {
    transform: scale3d(1.125, 1.125, 1.125);
  }
  .mq-face {
    position: absolute;
    image-rendering: pixelated;
    background-repeat: no-repeat;
    backface-visibility: hidden;
  }
  .clip :global(.mq-breath),
  .clip :global(.mq-anim),
  :global(.mq.exit) :global(.mq-breath),
  :global(.mq.exit) :global(.mq-anim) {
    animation: none !important;
  }
  /* корень клипа вращается вокруг таза (Pose.rootOffset в моде), а не вокруг ступней */
  .clip :global(.mq-breath),
  :global(.mq.exit) :global(.mq-breath) {
    transform-origin: 50% 62.5%;
  }
  .mq-hips {
    left: 50%;
    top: 0;
  }
  .mq-torso {
    left: 0;
    top: 0;
  }
  .sk {
    background-image: var(--skin);
  }
  .ghost .sk {
    opacity: 0.13;
  }
  .mq-cape {
    transform-origin: 50% 0;
    transform: rotateX(-8deg);
  }
  .mq-wings {
    left: 0;
    top: 0;
  }
  .mq-wing {
    position: absolute;
    top: 0;
    width: calc(var(--px) * 14);
    height: calc(var(--px) * 11);
  }
  .small .mq-wing {
    width: calc(var(--px) * 9);
    height: calc(var(--px) * 7);
  }
  .mq-wing svg {
    width: 100%;
    height: 100%;
    display: block;
  }
  .mq-wing path {
    fill: var(--w1);
    stroke: var(--w2);
    stroke-width: 2.5;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  .mq-wing .lay2 {
    position: absolute;
    inset: 18% 10% 0 6%;
    width: 70%;
    height: 72%;
    transform: translateZ(-2px);
  }
  .mq-wing .lay2 path {
    fill: var(--w2);
    stroke: var(--w3);
  }
  .mq-wing.l .lay2 {
    transform: translateZ(-2px) scaleX(-1);
  }
  .mq-wing path.lo {
    fill: var(--w2);
  }
  .w-insect .mq-wing path {
    fill: color-mix(in srgb, var(--w1) 70%, transparent);
  }
  .w-crystal .mq-wing path {
    fill: color-mix(in srgb, var(--w1) 75%, transparent);
    stroke: var(--w3);
  }
  .mq-wing.r {
    left: 0;
    transform-origin: 0 20%;
  }
  .mq-wing.l {
    right: 0;
    transform-origin: 100% 20%;
  }
  .mq-wing.l svg {
    transform: scaleX(-1);
  }
  .mq-pet {
    position: absolute;
    left: calc(105% + var(--pet-dx, 0px));
    bottom: 0;
    width: 0;
    height: 0;
    transform-style: preserve-3d;
  }
  .mq-pet.fly {
    bottom: 20%;
  }
</style>
