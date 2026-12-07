<script lang="ts" module>
  import { hasWebGL2 } from './renderer';
  // WebGL2 проверяем один раз за запуск: нет — везде статичный снимок CSS-манекена (без анимации, без падений)
  let gl2: boolean | null = null;
  export const webgl2 = () => (gl2 ??= hasWebGL2());
  const images = new Map<string, Promise<HTMLImageElement | null>>();
  /** Картинка по URL один раз (скины, плащи, текстуры питомцев, атлас частиц) */
  export function image(url: string): Promise<HTMLImageElement | null> {
    let p = images.get(url);
    if (!p) {
      p = new Promise((ok) => {
        const img = new Image();
        img.onload = () => ok(img);
        img.onerror = () => ok(null);
        img.src = url;
      });
      if (images.size > 64) images.clear();
      images.set(url, p);
    }
    return p;
  }
</script>

<script lang="ts">
  // Манекен Мастерской на WebGL2 (cosmetics-hd, 04.12; владелец: «Мастерская сильно лагает, когда надето несколько
  // вещей… делай настоящее решение»). Один холст и одна сцена вместо сотен 3D-повёрнутых span: тело со скином, вещи
  // (HD-воксели моделей мода — те же тени, что в игре), коробки вещей без модели, плащ, предмет танца, питомец, аура —
  // по draw call на материал, кости — матрицами в шейдере. Клипы танцев и эмоций — те же (clip.ts, гибкий риг flex.ts).
  // Один общий цикл кадров (ticker.ts); вне экрана, в фоне и во сне лаунчера — стоит. Пропсы — как у Mannequin.svelte.
  import { untrack } from 'svelte';
  import Mannequin from '../Mannequin.svelte';
  import { GlRenderer, canvasScale, type TexSlot } from './renderer';
  import { integratedGpu } from '../../logic/boost';
  import { app } from '../../state/app.svelte';
  import { Scene, newFrame, type LookInput } from './scene';
  import { subscribe, kick, setPause } from './ticker';
  import { watchVisible } from '../inView';
  import { sleep } from '../../state/sleep.svelte';
  import { perf } from '../../state/perf.svelte';
  import type { VModel } from '../vox';
  import { faceTexture, lookOf, petSpeciesOf, wingPalette, wingTexture } from './look';
  import { blink } from '../../skins/skinplus';
  import { writePass, writeShadow, Trail, TRAIL_N } from './sprites';
  import { clipTime, type Clip, type Pose } from '../clip';
  import { ClipTable, PoseBuf, blendInto, builtinClip } from './pose';
  import { isFlexClip } from '../flex';
  import { loadProps, propFor, propScale, summonInto, type PropsFile } from '../props';
  import { clipFor, fade, loadPets, parseAnims, poseRig, type Layer as PetLayer, type PetClip, type PetSpecies, type PetState } from '../pets';
  import { loadWearFx, wearLayers, type WearFx } from '../wearFx';
  import { rarest, rarityLayer } from '../rarityFx';
  import { capacity, emit, layersOf, STRIDE as FX_STRIDE } from '../auraFx';
  import type { WItem } from '../catalog';
  import type { SkinPlusView } from '../../skins/SkinPlusLayer.svelte';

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
    items?: Partial<Record<string, WItem | null>>;
    models?: Record<string, VModel> | null;
    cape?: string | null;
    capeItem?: WItem | null;
    move?: { id: string; sub: string } | null;
    still?: boolean;
    clip?: Clip | null;
    rate?: number;
    paused?: boolean;
    seek?: number | null;
    fx?: boolean;
    ghost?: boolean;
    skinplus?: SkinPlusView | null;
    label?: string;
  } = $props();

  setPause(() => sleep.asleep);
  $effect(() => {
    if (!sleep.asleep) kick();
  });

  const useGl = $derived(webgl2());

  /* ---------- образ → входные данные сцены (общий lookOf: те же решения, что у Mannequin.svelte) ---------- */
  let propsF = $state<PropsFile | null>(null);
  $effect(() => {
    if (move || clip) void loadProps().then((f) => (propsF = f));
  });
  const prop = $derived(propFor(propsF, move?.id));
  let pets = $state<Awaited<ReturnType<typeof loadPets>>>(null);
  $effect(() => {
    if (items.pet && !pets) void loadPets().then((b) => (pets = b));
  });
  const petSp = $derived(petSpeciesOf(items, pets));
  const look = $derived<LookInput>(
    lookOf({ slim, items, models, cape, capeItem, skinplus, fx, pets, prop: prop && propsF ? { model: prop.model, file: propsF } : null }),
  );
  const scene = $derived(useGl ? new Scene(look) : null);

  // аура и лёгкие эффекты вещей + искры редкости (тот же лимит четырёх слоёв, что в моде)
  let wearF = $state<Record<string, WearFx> | null>(null);
  $effect(() => {
    if (fx && Object.keys(items).length) void loadWearFx().then((f) => (wearF = f ?? {}));
  });
  const fxLayers = $derived.by(() => {
    if (!fx) return [];
    const own = wearF ? wearLayers(Object.values(items).flatMap((it) => (it && it.slot !== 'aura' && wearF![it.key] ? [wearF![it.key]] : []))) : [];
    const r = rarest(items), rl = r ? rarityLayer(r.tier, r.slot) : null;
    const wear = rl && own.length < 4 ? [...own, rl] : own;
    const spec = items.aura?.aura ?? null;
    return [...(spec ? layersOf(spec) : []), ...wear];
  });
  const fxBuf = $derived(new Float32Array(Math.max(1, capacity(fxLayers)) * FX_STRIDE));

  /* ---------- холст, рендер, кадр ---------- */
  let canvas = $state<HTMLCanvasElement>();
  let host = $state<HTMLElement>();
  let renderer: GlRenderer | null = null;
  let failed = $state(false);
  let visible = $state(true);
  const frame = newFrame();
  // размеры холста в пикселях скина: шире и выше фигуры (крылья, аура, питомец сбоку), центр — середина роста
  const CW = 46, CH = 54;

  $effect(() => {
    const cv = canvas;
    if (!cv) return;
    try {
      renderer = new GlRenderer(cv);
      // качество: без видеокарты — 0, встроенная или слабый ПК — 1, иначе 2 (дальше снижается по долгим кадрам)
      tier = renderer.software ? 0 : integratedGpu(app.system) || !perf.rich ? 1 : 2;
      renderer.halos = tier >= 1;
    } catch {
      failed = true;
      return;
    }
    const r = renderer;
    return () => {
      r.dispose();
      if (renderer === r) renderer = null;
    };
  });
  $effect(() => {
    const el = host;
    if (!el) return;
    return watchVisible(el, (v) => ((visible = v), v && kick()));
  });
  // габарит фигуры с вещами (без ауры и ореолов) в пикселях скина от рамки .mq — для подгонки сцены Мастерской (fit.ts)
  let bounds = $state<[number, number, number, number] | null>(null);
  $effect(() => {
    const s = scene;
    if (!s) return;
    const f = newFrame();
    f.yaw = untrack(() => yaw);
    f.pitch = untrack(() => pitch);
    f.live = false;
    const W = s.update(f), dist = 1400 / untrack(() => px);
    let l = Infinity, t = Infinity, r = -Infinity, b = -Infinity;
    for (const m of ['color', 'glow', 'glass', 'skin', 'cape', 'pet', 'petGlow', 'petGlass'] as const) {
      const B = s.B[m];
      for (let i = 0; i < B.n; i += 3) {
        const o = i * 10, k = B.f[o + 9] * 16, x = B.f[o], y = B.f[o + 1], z = B.f[o + 2];
        const wx = W[k] * x + W[k + 4] * y + W[k + 8] * z + W[k + 12], wy = W[k + 1] * x + W[k + 5] * y + W[k + 9] * z + W[k + 13], wz = W[k + 2] * x + W[k + 6] * y + W[k + 10] * z + W[k + 14];
        if (!(wx === wx) || (wx === 0 && wy === 0 && wz === 0)) continue;
        const p = dist / Math.max(1, dist - wz), sx = wx * p + 8, sy = (wy - 16) * p + 16;
        l = Math.min(l, sx); r = Math.max(r, sx); t = Math.min(t, sy); b = Math.max(b, sy);
      }
    }
    bounds = l < r ? [l, t, r, b] : null;
  });
  // геометрия и текстуры
  let ready = $state(0);
  $effect(() => {
    const s = scene;
    if (!s || !canvas) return;
    void canvas;
    untrack(() => {
      renderer?.setScene(s);
      ready++;
    });
  });
  const texJob = (slot: TexSlot, url: string | null | undefined) => {
    if (!url) return;
    let live = true;
    void image(url).then((img) => {
      if (live && img && renderer) (renderer.setTexture(slot, img), ready++, kick());
    });
    return () => (live = false);
  };
  $effect(() => (canvas ? texJob('skin', skin) : undefined));
  $effect(() => (canvas ? texJob('cape', cape) : undefined));
  $effect(() => (canvas ? texJob('pet', petSp?.tex) : undefined));
  $effect(() => (canvas ? texJob('sptex', skinplus?.tex) : undefined));
  // текстуры, которые рисует код: три кадра лица Skin+ и SVG-крылья вещи без модели
  const canvasTex = (slot: TexSlot, c: HTMLCanvasElement | null) => {
    if (c && renderer) (renderer.setTexture(slot, c), untrack(() => ready++), kick()); // untrack: эффект не читает ready
  };
  $effect(() => (canvas ? canvasTex('face', faceTexture(skinplus)) : undefined));
  $effect(() => (canvas && look.svgWings ? canvasTex('wing', wingTexture(look.svgWings.shape, wingPalette(items.wings))) : undefined));
  $effect(() => (canvas && (fxLayers.length || prop?.model.fx) ? texJob('atlas', '/nexus/aura-fx.png') : undefined));

  // ---- клип: вход из показанной позы за 0,28 с, выход — концовка и возврат в стойку за 0,36 с (как Mannequin).
  // Позы — таблицей клипа и готовыми буферами (pose.ts): в кадре ни одного нового объекта.
  const ease = (x: number) => x * x * x * (x * (x * 6 - 15) + 10);
  const tables = new WeakMap<Clip, ClipTable>();
  const tableOf = (c: Clip) => {
    let t = tables.get(c);
    if (!t) tables.set(c, (t = new ClipTable(c)));
    return t;
  };
  const rawB = new PoseBuf(), poseB = new PoseBuf(), shownB = new PoseBuf(), entryB = new PoseBuf(), tmpB = new PoseBuf();
  let hasShown = false, hasEntry = false;
  let cur: Clip | null = null;
  let elapsed = 0, exitFrom: Clip | null = null, exitT = 0, exitAt = 0, born = 0;
  let pose: Pose | null = null;
  // «Шаг» и «Сидит» без клипа мода — свои клипы (pose.ts WALK, SIT) вместо CSS-хореографии
  const effClip = $derived(clip ?? builtinClip(move?.id));
  function clipStep(dt: number) {
    const c = effClip;
    if (c !== cur) {
      if (cur && !c) {
        // выход: концовка (sections.outro), потом плавно в стойку
        exitFrom = cur;
        exitAt = clipTime(cur, elapsed);
        exitT = 0;
      } else exitFrom = null;
      cur = c;
      if (c) {
        hasEntry = hasShown;
        if (hasShown) entryB.copy(shownB);
        elapsed = 0;
        born = frame.t;
      }
    }
    frame.flex = false;
    if (c) {
      frame.flex = isFlexClip(c);
      const T = tableOf(c);
      if (seek !== null || paused) {
        T.at(seek !== null ? seek * c.len : clipTime(c, elapsed), rawB);
        blendInto(hasEntry ? entryB : null, rawB, 1, poseB, shownB, tmpB);
      } else {
        elapsed += dt * rate;
        T.at(clipTime(c, elapsed), rawB);
        blendInto(hasEntry ? entryB : null, rawB, ease(Math.min(1, elapsed / 0.28)), poseB, shownB, tmpB);
      }
      hasShown = true;
      pose = poseB.asPose;
      return true;
    }
    if (exitFrom) {
      const out = exitFrom.sec?.outro;
      const from = out && exitAt < out[0] ? out[0] : null;
      const outLen = from !== null && out ? out[1] - out[0] : 0;
      const hold = from !== null && out ? out[1] : exitAt;
      exitT += dt * rate;
      frame.flex = isFlexClip(exitFrom);
      const tt = exitT < outLen ? (from ?? 0) + exitT : hold;
      const w = exitT < outLen ? 1 : 1 - ease(Math.min(1, (exitT - outLen) / 0.36));
      tableOf(exitFrom).at(tt, rawB);
      blendInto(null, rawB, w, poseB, shownB, tmpB);
      pose = poseB.asPose;
      if (w <= 0) (exitFrom = null), (pose = null), (hasShown = false), (frame.flex = false);
      return !!exitFrom;
    }
    pose = null;
    hasShown = false;
    return false;
  }

  // ---- питомец Bedrock: те же состояния, что Pet3D (стоит, сидит, радуется в танце, идёт в «Шаге»), моргание
  let petClips: Record<string, PetClip> = {};
  let petSpecies: PetSpecies | null = null;
  const pw: Record<PetState, number> = { idle: 1, move: 0, sit: 0, happy: 0 };
  const pt: Record<PetState, number> = { idle: 0, move: 0, sit: 0, happy: 0 };
  let blinkT = 0, petAuto = 0, petPose: Float64Array | null = null;
  const PET_STATES: PetState[] = ['idle', 'move', 'sit', 'happy'];
  const petPool: PetLayer[] = Array.from({ length: 5 }, () => ({ clip: null as unknown as PetClip, t: 0, w: 0 }));
  const petLayers: PetLayer[] = [];
  function petStep(dt: number) {
    const P = look.pet;
    if (!P || !petSp) return (frame.petPose = null);
    if (petSpecies !== petSp.sp) (petSpecies = petSp.sp), (petClips = parseAnims(petSp.sp.animation)), (petPose = null);
    petAuto += dt;
    blinkT += dt;
    const dancing = !!move && move.id !== 'walk' && !paused;
    const want: PetState = dancing ? 'happy' : move?.id === 'walk' && !paused ? 'move' : petAuto % 15 > 8 ? 'sit' : 'idle';
    fade(pw, want, dt);
    // слои — готовые объекты и один массив (без новых в кадре)
    const layers = petLayers;
    layers.length = 0;
    let li = 0;
    for (const s of PET_STATES) {
      pt[s] += dt;
      const c = clipFor(petClips, s);
      if (c && pw[s] > 0.001) {
        const L = petPool[li++];
        (L.clip = c), (L.t = pt[s]), (L.w = pw[s]);
        layers.push(L);
      }
    }
    if (petClips.blink) {
      const L = petPool[li++];
      (L.clip = petClips.blink), (L.t = blinkT), (L.w = 1);
      layers.push(L);
    }
    petPose = poseRig(P.rig, layers, petPose ?? undefined);
    frame.petPose = petPose;
    frame.petLift = (petSp.sp.hover ?? 0) * (1 - pw.sit * (petSp.sp.kind === 'fly' ? 1 : 0.5));
    frame.petYaw = move?.id === 'walk' ? 30 : 0;
  }

  // ---- частицы
  let auraT = 2.3, auraQ = 1, slowFrames = 0, frames = 0;
  const FXI = { normal: 0, add: 0, trail: 0, shadow: 0 };
  let tier = 2, avgDt = 0.016, sinceTier = 0;
  // предмет танца (PropFx.svelte): частицы с точек предмета и след взмаха — в мировых координатах, пул без аллокаций
  const PMAX = 160;
  const pBuf = new Float32Array(PMAX * FX_STRIDE), pBits = new Uint32Array(pBuf.buffer), pVel = new Float32Array(PMAX * 4);
  let pN = 0;
  const IDENT = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  const trails = [new Trail(), new Trail()];
  const owed = new Float32Array(16);
  const NO_EMIT: never[] = [];
  const PA = [0, 0, 0], PB = [0, 0, 0];
  const at3 = (W: Float32Array, o: number, x: number, y: number, z: number, out: number[]) => {
    out[0] = W[o] * x + W[o + 4] * y + W[o + 8] * z + W[o + 12];
    out[1] = W[o + 1] * x + W[o + 5] * y + W[o + 9] * z + W[o + 13];
    out[2] = W[o + 2] * x + W[o + 6] * y + W[o + 10] * z + W[o + 14];
    return out;
  };
  const SUMMON: [number, number] = [0, 0];
  /** Новая частица предмета в мировой точке PA (пул на PMAX, без аллокаций) */
  function spawnP(cell: number, color: number, life: number, s0: number, s1: number, add: boolean, flat: boolean, up: number, spread: number, spin: number, a: number) {
    if (pN >= PMAX) return;
    const i = pN++, b = i * FX_STRIDE;
    pBuf[b] = PA[0]; pBuf[b + 1] = PA[1]; pBuf[b + 2] = PA[2]; pBuf[b + 4] = pBuf[b + 5] = 0;
    pBuf[b + 3] = spin * (Math.random() < 0.5 ? -1 : 1); // скорость вращения (спрайт поле 3 не читает)
    pBuf[b + 6] = s0 + Math.random() * (s1 - s0);
    pBuf[b + 7] = a;
    pBits[b + 8] = color & 0xffffff;
    pBuf[b + 9] = cell;
    pBuf[b + 10] = Math.random() * Math.PI * 2;
    pBuf[b + 11] = (add ? 1 : 0) | (flat ? 2 : 0);
    pBuf[b + 12] = pBuf[b + 13] = 1;
    pVel[i * 4] = (Math.random() - 0.5) * spread * 2;
    pVel[i * 4 + 1] = -up + (Math.random() - 0.5) * spread;
    pVel[i * 4 + 2] = 0; // возраст
    pVel[i * 4 + 3] = life * (0.75 + Math.random() * 0.5);
  }
  // вспышка призыва (PropFx): один раз на клип, когда предмет появился в руке — у кисти (точка хвата, 10 px от начала)
  let burstFor: Clip | null = null;
  /** Звёзд во вспышке по качеству: полное — 16, встроенная видеокарта — 8, без видеокарты — только сама вспышка */
  const BURST_STARS = [0, 8, 16];
  function propFx(dt: number, W: Float32Array, s: Scene) {
    const pfx = prop?.model.fx;
    if (!pfx || !cur || !fx || paused || seek !== null || still) {
      if (!cur) burstFor = null; // движение закончилось — следующий запуск снова со вспышкой
      pN = 0;
      for (const t of trails) t.clear();
      return;
    }
    const sm = pfx.summon;
    if (sm && burstFor !== cur && frame.propS > 0.05) {
      burstFor = cur;
      for (let bi = 0; bi < s.propBones.length && bi < 2; bi++) {
        at3(W, s.propBones[bi] * 16, 0, 10, 0, PA);
        for (let k = 0; k < BURST_STARS[tier]; k++) spawnP(3, k % 2 ? 0xffffff : sm.c, 0.6, 1.2, 2.2, true, false, 0, 22, 0, 1);
        spawnP(18, sm.c, 0.45, 10, 12, true, false, 0, 0, 0, 1);
      }
    }
    // постоянные частицы и след — только при полном качестве (без видеокарты и на встроенной — без них)
    const full = tier === 2;
    for (let bi = 0; bi < s.propBones.length && bi < 2; bi++) {
      const o = s.propBones[bi] * 16, tr = trails[bi];
      tr.tick(dt);
      if (frame.propS < 0.3) {
        tr.clear();
        continue;
      }
      if (pfx.trail && full) tr.push(at3(W, o, pfx.trail.a[0], pfx.trail.a[1], -pfx.trail.a[2], PA), at3(W, o, pfx.trail.b[0], pfx.trail.b[1], -pfx.trail.b[2], PB));
      const em = full ? (pfx.emit ?? NO_EMIT) : NO_EMIT;
      for (let ei = 0; ei < em.length && ei < 8; ei++) {
        const e = em[ei], k = bi * 8 + ei;
        owed[k] += e.rate * dt;
        while (owed[k] >= 1) {
          owed[k] -= 1;
          const m = Math.random(), q = e.q ?? e.p;
          at3(W, o, e.p[0] + (q[0] - e.p[0]) * m, e.p[1] + (q[1] - e.p[1]) * m, -(e.p[2] + (q[2] - e.p[2]) * m), PA);
          spawnP(e.cell, e.c[Math.floor(Math.random() * e.c.length)], e.life, e.sz[0], e.sz[1], !!e.add, !!e.flat, e.up, e.spread, e.spin ?? 0, e.a ?? 1);
        }
      }
    }
    // жизнь частиц: дрейф по скорости, гаснут к концу; умершие — на место последней
    for (let i = 0; i < pN; i++) {
      const b = i * FX_STRIDE, v = i * 4;
      pVel[v + 2] += dt;
      const age = pVel[v + 2], life = pVel[v + 3];
      if (age >= life) {
        pN--;
        if (i < pN) {
          pBuf.copyWithin(b, pN * FX_STRIDE, pN * FX_STRIDE + FX_STRIDE);
          pVel.copyWithin(v, pN * 4, pN * 4 + 4);
        }
        i--;
        continue;
      }
      pBuf[b] += pVel[v] * dt;
      pBuf[b + 1] += pVel[v + 1] * dt;
      pBuf[b + 10] += pBuf[b + 3] * dt;
      pBuf[b + 7] = Math.min(1, (1 - age / life) * 1.4);
    }
  }
  const EMIT = { t: 0, q: 1, e: 0 };
  function draw(now: number, dt: number) {
    const r = renderer, s = scene;
    if (!r || !s || !canvas || r.lost) return;
    const animated = !still && (perf.motion || !!effClip);
    frame.t += animated ? dt : 0;
    frame.yaw = yaw;
    frame.pitch = pitch;
    frame.live = animated;
    frame.walk = move?.id === 'walk' && !paused;
    frame.blink = skinplus?.sel.face && animated ? blink(skinplus.seed, now) : 0;
    clipStep(animated || effClip ? dt : 0);
    frame.pose = pose;
    // предмет танца: призыв (вырастает с оборотами) и окно показа по времени клипа
    if (prop && cur) {
      const turnsP = prop.model.fx?.summon?.turns ?? 0;
      summonInto(turnsP, still || paused || seek !== null ? 9 : frame.t - born, SUMMON);
      const ss = SUMMON[0], rr = SUMMON[1];
      frame.propS = ss * (prop.show ? propScale(prop.show, clipTime(cur, elapsed)) : 1);
      frame.propR = rr;
    } else (frame.propS = 1), (frame.propR = 0);
    petStep(animated ? dt : 0);
    const world = s.update(frame);
    // аура: время ауры идёт быстрее в танце; при долгих кадрах подряд частиц меньше (как Aura.svelte)
    const fxInfo = FXI;
    const nA = fxLayers.length ? capacity(fxLayers) : 0;
    const n0 = nA + PMAX + 2 * TRAIL_N; // аура, предмет, след; тень — последней
    const { f, u } = r.fxBuffer(n0);
    // долгие кадры подряд (>45 мс в среднем, ~1 с) — качество на ступень ниже: чёткость, частицы, след
    if (animated && dt > 0) {
      avgDt = avgDt * 0.95 + dt * 0.05;
      if (++sinceTier > 60 && avgDt > 0.045 && tier > 0) (tier--, (sinceTier = 0), (r.halos = tier >= 1));
    }
    propFx(animated ? dt : 0, world, s);
    let n = 0;
    if (fxLayers.length && r.hasTexture('atlas')) {
      auraT += dt * (1 + (clip && !paused ? 0.6 : 0));
      if (dt > 0.03) slowFrames++;
      if (++frames % 60 === 0) (slowFrames > 20 && (auraQ = Math.max(0.35, auraQ * 0.7)), (slowFrames = 0));
      EMIT.t = auraT;
      EMIT.q = Math.min(auraQ, tier === 2 ? 1 : tier === 1 ? 0.6 : 0.35);
      EMIT.e = clip && !paused ? 1 : 0;
      n = emit(fxLayers, EMIT, fxBuf);
    }
    // слоты: обычные (аура, предмет) → со сложением (аура, предмет) → след → … → тень
    const atlas = r.hasTexture('atlas'), id = s.defs.length;
    let slot = 0;
    if (atlas) slot = writePass(pBuf, pN, IDENT, 0, f, u, id, false, writePass(fxBuf, n, world, s.auraBone * 16, f, u, id, false, 0));
    fxInfo.normal = slot;
    if (atlas) slot = writePass(pBuf, pN, IDENT, 0, f, u, id, true, writePass(fxBuf, n, world, s.auraBone * 16, f, u, id, true, slot));
    fxInfo.add = slot - fxInfo.normal;
    const tc = prop?.model.fx?.trail;
    const t0 = slot;
    if (tc && tier === 2) for (const tr of trails) slot = tr.write(f, u, id, slot, 0.2 * (tc.w ?? 1), tc.c[0] ?? 0xffffff, 0.9);
    fxInfo.trail = slot - t0;
    fxInfo.shadow = n0;
    writeShadow(f, u, fxInfo.shadow, s.defs.length);
    // чёткость: не ниже плотности экрана, до 2×; неподвижный кадр без видеокарты — с запасом 2× (renderer.ts canvasScale)
    const dpr = canvasScale(tier, moving);
    r.render(CW * px, CH * px, dpr, px, world, s.defs.length, ghost ? 0.25 : 1, fxInfo);
  }
  // подписка на общий цикл: живёт, пока виден и есть что двигать; иначе — один кадр после изменений
  let dirty = true, moving = false;
  $effect(() => {
    void ready, scene, yaw, pitch, clip, paused, seek, rate, fxLayers, still, items, ghost, px;
    dirty = true;
    kick();
  });
  $effect(() => {
    if (!useGl) return;
    return subscribe({
      live: () => {
        if (!visible || !renderer) return false;
        const now = (!still && perf.motion) || (!!effClip && !paused && seek === null) || !!exitFrom || frame.walk || pN > 0;
        // остановились — ещё один кадр, уже в полной чёткости (canvasScale)
        if (moving && !now) dirty = true;
        moving = now;
        return moving || dirty;
      },
      frame: (now, dt) => {
        dirty = false;
        draw(now, dt);
      },
    });
  });
</script>

{#if !useGl || failed}
  <!-- нет WebGL2 (или Skin+): прежний CSS-манекен; без WebGL2 — неподвижный снимок, чтобы не грузить слабый ПК -->
  <Mannequin {skin} {slim} {px} {yaw} {pitch} {items} {models} {cape} {capeItem} {move} still={still || !webgl2()} {clip} {rate} {paused} {seek} {fx} {ghost} {skinplus} {label} />
{:else}
  <div class="mq" bind:this={host} style:width="{16 * px}px" style:height="{32 * px}px" role="img" aria-label={label}>
    {#if bounds}<span class="gl-bounds" style:left="{bounds[0] * px}px" style:top="{bounds[1] * px}px" style:width="{(bounds[2] - bounds[0]) * px}px" style:height="{(bounds[3] - bounds[1]) * px}px" aria-hidden="true"></span>{/if}
    <canvas bind:this={canvas} class="gl" style:width="{CW * px}px" style:height="{CH * px}px" style:left="{(16 - CW) / 2 * px}px" style:top="{(16 - CH / 2) * px}px" aria-hidden="true"></canvas>
  </div>
{/if}

<style>
  .mq {
    position: relative;
    display: block;
  }
  .gl {
    position: absolute;
    pointer-events: none;
  }
  .gl-bounds {
    position: absolute;
    pointer-events: none;
    visibility: hidden;
  }
</style>
