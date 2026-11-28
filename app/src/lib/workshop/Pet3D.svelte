<script lang="ts">
  // Питомец в Мастерской: та же модель Bedrock и те же анимации, что в моде (pets.ts). CSS 3D: кость — один элемент
  // с матрицей кадра, грань — элемент с кусочком текстуры (пиксели без сглаживания), освещение — по стороне грани,
  // как в Minecraft (верх светлее, низ темнее). Состояния: сидит / стоит / радуется (танец хозяина или наведение).
  import { onMount } from 'svelte';
  import { buildRig, clipFor, fade, loadPets, parseAnims, poseRig, type PetClip, type PetSpecies, type PetState, type Quad, type Rig, type Vec3 } from './pets';

  let {
    id,
    px = 12,
    yaw = 0,
    happy = false,
    walking = false,
    walkYaw = 0,
    still = false,
    force = null,
    zoom = 1,
    lift: liftK = 1,
  }: {
    /** id питомца из каталога (cat-black, fox, …) */
    id: string;
    /** пикселей экрана на пиксель скина (как у манекена) */
    px?: number;
    /** поворот, градусы (0 — мордой к зрителю) */
    yaw?: number;
    /** хозяин танцует — питомец радуется */
    happy?: boolean;
    /** хозяин идёт («Шаг» в Мастерской) — питомец идёт или летит рядом */
    walking?: boolean;
    /** доворот при ходьбе, градусы: чтобы идти в ту же сторону, что хозяин */
    walkYaw?: number;
    /** без анимации (миниатюры) */
    still?: boolean;
    /** принудительное состояние (снимки, превью) */
    force?: PetState | null;
    zoom?: number;
    /** доля высоты парения (1 — как в игре; миниатюрам меньше) */
    lift?: number;
  } = $props();

  let sp = $state<PetSpecies | null>(null);
  let texUrl = $state('');
  let missing = $state(false);
  const rig = $derived(sp ? buildRig(sp.geo) : null);
  const clips = $derived<Record<string, PetClip>>(sp ? parseAnims(sp.animation) : {});
  const k = $derived(px * (sp?.scale ?? 0.6) * zoom);

  $effect(() => {
    const want = id;
    let live = true;
    loadPets().then((b) => {
      if (!live) return;
      const p = b?.pets[want];
      const s = p ? b!.species[p.species] : null;
      missing = !s;
      sp = s ?? null;
      texUrl = p ? `/nexus/pets/${p.texture}${b?.rev ? `?v=${b.rev}` : ''}` : '';
    });
    return () => (live = false);
  });

  // Затенённые копии текстуры: верх 1, бока по z 0,86, бока по x 0,72, низ 0,55 (свечение — без тени).
  const LEVELS = [1, 0.86, 0.72, 0.55];
  let shaded = $state<string[]>([]);
  $effect(() => {
    const url = texUrl;
    if (!url) return;
    let live = true;
    shaded = LEVELS.map(() => url);
    const img = new Image();
    img.onload = () => {
      if (!live || typeof document === 'undefined') return;
      const out: string[] = [];
      for (const l of LEVELS) {
        const c = document.createElement('canvas');
        c.width = img.width; c.height = img.height;
        const g = c.getContext('2d');
        if (!g) { out.push(url); continue; }
        g.drawImage(img, 0, 0);
        if (l < 1) {
          const d = g.getImageData(0, 0, c.width, c.height);
          for (let i = 0; i < d.data.length; i += 4) { d.data[i] *= l; d.data[i + 1] *= l; d.data[i + 2] *= l * 1.04; }
          g.putImageData(d, 0, 0);
        }
        out.push(c.toDataURL());
      }
      shaded = out;
    };
    img.src = url;
    return () => (live = false);
  });

  // ---- грани: матрица из углов (в пространстве CSS: y вниз), размер — по текселям
  const css = (p: Vec3, s: number): Vec3 => [p[0] * s, -p[1] * s, p[2] * s];
  function faceStyle(q: Quad, s: number, r: Rig): string {
    let [tl, tr, br, bl] = q.pts.map((p) => css(p, s));
    let [u0, v0, u1, v1] = q.uv;
    if (u0 > u1) { [tl, tr] = [tr, tl]; [bl, br] = [br, bl]; [u0, u1] = [u1, u0]; }
    if (v0 > v1) { [tl, bl] = [bl, tl]; [tr, br] = [br, tr]; [v0, v1] = [v1, v0]; }
    void br;
    const W = (u1 - u0) * s, H = (v1 - v0) * s;
    const a = [(tr[0] - tl[0]) / W, (tr[1] - tl[1]) / W, (tr[2] - tl[2]) / W];
    const b = [(bl[0] - tl[0]) / H, (bl[1] - tl[1]) / H, (bl[2] - tl[2]) / H];
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    const l = Math.hypot(n[0], n[1], n[2]) || 1;
    n = n.map((x) => x / l);
    const m = [a[0], a[1], a[2], 0, b[0], b[1], b[2], 0, n[0], n[1], n[2], 0, tl[0], tl[1], tl[2], 1].map((x) => +x.toFixed(4));
    const lvl = q.mat === 2 ? 0 : q.face === 'up' ? 0 : q.face === 'down' ? 3 : q.face === 'north' || q.face === 'south' ? 1 : 2;
    return `width:${W.toFixed(2)}px;height:${H.toFixed(2)}px;transform:matrix3d(${m.join(',')});background-image:url("${shaded[lvl] ?? texUrl}");background-size:${(r.tw * s).toFixed(2)}px ${(r.th * s).toFixed(2)}px;background-position:${(-u0 * s).toFixed(2)}px ${(-v0 * s).toFixed(2)}px`;
  }
  const byBone = $derived(rig ? rig.bones.map((_, i) => rig.quads.filter((q) => q.bone === i)) : []);

  // ---- кадр
  // элементы костей: $state, чтобы bind:this в {#each} был реактивным (иначе предупреждение Svelte на каждую кость)
  const els = $state<HTMLElement[]>([]);
  let liftEl: HTMLElement | null = $state(null);
  let rootEl: HTMLElement | null = $state(null);
  // поворот плавно догоняет нужный (при ходьбе питомец смотрит туда же, куда идёт хозяин)
  let shownYaw: number | null = null;
  let pose: Float64Array | null = null;
  const weights: Record<PetState, number> = { idle: 1, move: 0, sit: 0, happy: 0 };
  const times: Record<PetState, number> = { idle: 0, move: 0, sit: 0, happy: 0 };
  let blinkT = 0, auto = 0, poke = 0;
  let current: PetState = 'idle';
  function target(): PetState {
    if (force) return force;
    if (happy || poke > 0) return 'happy';
    if (walking) { auto = 0; return 'move'; }
    // само по себе: стоит ~8 с, садится на ~7 с (летающие и духи не садятся в воздухе — у них свой sit)
    return auto % 15 > 8 ? 'sit' : 'idle';
  }
  function frame(dt: number) {
    if (!rig || !sp) return;
    auto += dt; poke = Math.max(0, poke - dt); blinkT += dt;
    const want = target();
    if (want !== current && weights[want] < 0.05) times[want] = 0;
    current = want;
    fade(weights, want, dt);
    const layers = [];
    for (const s of Object.keys(weights) as PetState[]) {
      times[s] += dt;
      const c = clipFor(clips, s);
      if (c && weights[s] > 0.001) layers.push({ clip: c, t: times[s], w: weights[s] });
    }
    if (clips.blink) layers.push({ clip: clips.blink, t: blinkT, w: 1 });
    pose = poseRig(rig, layers, pose ?? undefined);
    // летающие и духи висят на высоте hover; сидя летающие садятся на землю, духи опускаются вполовину
    const lift = liftK * (sp.hover ?? 0) * (1 - weights.sit * (sp.kind === 'fly' ? 1 : 0.5));
    // hover — в пикселях скина игрока (как в моде: блок = 16), не в масштабе питомца
    if (liftEl) liftEl.style.transform = `translate3d(0,${(-lift * px * zoom).toFixed(2)}px,0)`;
    const wantYaw = yaw + (walking && !force ? walkYaw : 0);
    shownYaw = shownYaw == null || dt === 0 ? wantYaw : shownYaw + (wantYaw - shownYaw) * Math.min(1, dt * 5);
    if (rootEl) rootEl.style.transform = `rotateY(${(180 + shownYaw).toFixed(2)}deg)`;
    for (let i = 0; i < rig.bones.length; i++) {
      const el = els[i];
      if (!el) continue;
      const o = i * 16, M = pose;
      // F·M·F (F = diag(1, −1, 1)), перенос — в пикселях экрана
      el.style.transform = `matrix3d(${M[o]},${-M[o + 1]},${M[o + 2]},0,${-M[o + 4]},${M[o + 5]},${-M[o + 6]},0,${M[o + 8]},${-M[o + 9]},${M[o + 10]},0,${M[o + 12] * k},${-M[o + 13] * k},${M[o + 14] * k},1)`;
    }
  }

  onMount(() => {
    let raf = 0, last = performance.now();
    const loop = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (!document.hidden) frame(still ? 0 : dt);
      raf = still ? 0 : requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });
  $effect(() => {
    // поза сразу после загрузки (и для still — единственный кадр)
    if (rig && els.length) frame(0);
  });
</script>

{#if rig && !missing}
  <span class="pet3d" bind:this={rootEl} style:transform="rotateY({180 + yaw}deg)" onpointerenter={() => (poke = 2.4)} aria-hidden="true">
    <span class="lift" bind:this={liftEl}>
      {#each rig.bones as b, i (b.name)}
        <span class="bone" bind:this={els[i]}>
          {#each byBone[i] as q, j (j)}<span class="face" class:glow={q.mat === 2} style={faceStyle(q, k, rig)}></span>{/each}
        </span>
      {/each}
    </span>
  </span>
{/if}

<style>
  .pet3d {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
    transform-style: preserve-3d;
    pointer-events: auto;
  }
  .lift {
    position: absolute;
    left: 0;
    top: 0;
    transform-style: preserve-3d;
  }
  .bone {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
    transform-style: preserve-3d;
    transform-origin: 0 0 0;
  }
  .face {
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 0 0 0;
    backface-visibility: hidden;
    background-repeat: no-repeat;
    image-rendering: pixelated;
  }
  .face.glow {
    filter: drop-shadow(0 0 3px rgb(255 240 200 / 0.55));
  }
</style>
