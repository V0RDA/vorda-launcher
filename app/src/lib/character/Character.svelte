<script lang="ts">
  // Персонаж игрока на CSS 3D (ТЗ §6): кубоиды со скином 64×64 по UV-развёртке Minecraft,
  // image-rendering: pixelated. Ноль зависимостей; анимации — только transform.
  import { CAPE, PARTS, faceTransform, faces, headPitch, headYaw, type Cuboid } from './skin';
  import { pointer } from '../state/pointer.svelte';
  import { sleep } from '../state/sleep.svelte';

  type Cue = { kind: 'wave' | 'turn' | 'jump' | 'emote' | 'dive'; at: number; e?: string } | null;

  let {
    skin,
    cape = null,
    px = 12,
    still = false,
    track = true,
    yaw = -18,
    cue = null,
    windup = false,
    label = 'Персонаж игрока',
    sitting = false,
    title = 'Открыть Мастерскую',
    onclick,
  }: {
    skin: string;
    cape?: string | null;
    px?: number;
    still?: boolean;
    track?: boolean;
    yaw?: number;
    cue?: Cue;
    windup?: boolean;
    label?: string;
    /** Долго без дела — садится на землю (аудит: «живой» персонаж) */
    sitting?: boolean;
    title?: string;
    onclick?: () => void;
  } = $props();

  // Цвет век: пиксель лба над глазом, чтобы моргание подходило любому скину
  let lid = $state('#7a5034');
  $effect(() => {
    const img = new Image();
    img.onload = () => {
      try {
        const c = document.createElement('canvas');
        c.width = 64;
        c.height = 64;
        const x = c.getContext('2d', { willReadFrequently: true })!;
        x.drawImage(img, 0, 0);
        const d = x.getImageData(9, 10, 1, 1).data;
        lid = `rgb(${d[0]},${d[1]},${d[2]})`;
      } catch {
        /* скин с другого домена — оставим цвет по умолчанию */
      }
    };
    img.src = skin;
  });

  // Случайная эмоция раз в 20–40 с, пока лаунчер не спит. Длительность — по анимации;
  // две последние не повторяются, чтобы персонаж не казался зацикленным.
  type Emote = '' | 'wave' | 'nod' | 'spin' | 'hop' | 'look' | 'jump' | 'dive' | 'sink' | 'walk' | 'stretch' | 'cheer' | 'dance' | 'punch' | 'shrug';
  const IDLE: { e: Exclude<Emote, ''>; ms: number }[] = [
    { e: 'wave', ms: 1500 },
    { e: 'nod', ms: 1300 },
    { e: 'look', ms: 1700 },
    { e: 'walk', ms: 1700 },
    { e: 'stretch', ms: 2300 },
    { e: 'cheer', ms: 1500 },
    { e: 'dance', ms: 2100 },
    { e: 'punch', ms: 1000 },
    { e: 'shrug', ms: 1500 },
    { e: 'spin', ms: 1300 },
  ];
  let recent: Emote[] = [];
  let emote = $state<Emote>('');
  let emoteTimer: ReturnType<typeof setTimeout> | null = null;
  function play(e: typeof emote, ms = 1400) {
    emote = e;
    setTimeout(() => {
      if (emote === e) emote = '';
    }, ms);
  }
  $effect(() => {
    if (still || sleep.asleep) return;
    const loop = () => {
      emoteTimer = setTimeout(
        () => {
          const pool = IDLE.filter((x) => !recent.includes(x.e));
          const pick = pool[Math.floor(Math.random() * pool.length)];
          recent = [pick.e, ...recent].slice(0, 2);
          play(pick.e, pick.ms);
          loop();
        },
        20_000 + Math.random() * 20_000,
      );
    };
    loop();
    return () => {
      if (emoteTimer) clearTimeout(emoteTimer);
    };
  });

  // Для проверки анимаций в браузере: __vordaEmote('dance')
  if (import.meta.env.DEV) Object.assign(window, { __vordaEmote: (e: Exclude<Emote, ''>) => play(e, IDLE.find((x) => x.e === e)?.ms ?? 2600) });

  // Реакции на интерфейс: выбор сборки — поворот к карусели, запуск — прыжок в портал
  let turned = $state(false);
  let portal = $state(false);
  // Волна 3: прыжок вперёд в портал под ногами — ниже кромки портала фигура обрезается и «проваливается»
  let diving = $state(false);
  $effect(() => {
    // запуск игры (dive) играет и у неподвижного персонажа (слабый ПК): это одна CSS-анимация корпуса, без rAF
    if (!cue || (still && cue.kind !== 'dive')) return;
    if (cue.kind === 'turn') {
      turned = true;
      const t = setTimeout(() => (turned = false), 1600);
      return () => clearTimeout(t);
    }
    if (cue.kind === 'wave') play('wave');
    if (cue.kind === 'emote') {
      const it = IDLE.find((x) => x.e === cue.e) ?? { e: 'cheer' as const, ms: 1500 };
      play(it.e, it.ms);
    }
    if (cue.kind === 'dive') {
      // e: 'calm' — спокойная версия (28.11): без прыжка, плавно опускается в портал
      play(cue.e === 'calm' ? 'sink' : 'dive', 2600);
      diving = true;
      const t = setTimeout(() => (diving = false), 2600);
      return () => clearTimeout(t);
    }
    if (cue.kind === 'jump') {
      play('jump', 2200);
      portal = true;
      const t = setTimeout(() => (portal = false), 2600);
      return () => clearTimeout(t);
    }
  });

  const hy = $derived(still || !track || turned ? (turned ? -30 : 0) : headYaw(pointer.mx));
  const hp = $derived(still || !track ? 0 : turned ? 18 : headPitch(pointer.my));
  const bodyYaw = $derived(yaw + (turned ? -38 : 0));

  function cub(c: Cuboid, tex: number, texH = tex) {
    return faces(c).map((f) => ({
      name: f.name,
      style: `width:${f.fw * px}px;height:${f.fh * px}px;left:${((c.w - f.fw) * px) / 2}px;top:${((c.h - f.fh) * px) / 2}px;transform:${faceTransform(f.name, c, px)};background-size:${tex * px}px ${texH * px}px;background-position:${-f.tu * px}px ${-f.tv * px}px`,
    }));
  }

  // Положение суставов (тексели, от макушки); смещение кубоида от сустава
  const J = {
    head: { x: 0, y: 8, z: 0, oy: -8 },
    body: { x: 0, y: 8, z: 0, oy: 0 },
    armR: { x: -6, y: 8, z: 0, oy: 0 },
    armL: { x: 6, y: 8, z: 0, oy: 0 },
    legR: { x: -2, y: 20, z: 0, oy: 0 },
    legL: { x: 2, y: 20, z: 0, oy: 0 },
  } as const;

  const parts = $derived(
    (Object.keys(PARTS) as (keyof typeof PARTS)[]).map((k) => ({
      k,
      j: J[k],
      c: PARTS[k].base as Cuboid,
      base: cub(PARTS[k].base, 64),
      over: cub(PARTS[k].over, 64),
    })),
  );
  const capeFaces = $derived(cape ? cub(CAPE, 64, 32) : []);
</script>

<button
  class="char"
  class:still
  class:portal
  class:sit={sitting && !emote}
  style:--px="{px}px"
  style:width="{16 * px}px"
  style:height="{32 * px}px"
  aria-label={label}
  {title}
  {onclick}
>
  <span class="shadow" aria-hidden="true"></span>
  {#if portal}<span class="ring" aria-hidden="true"></span>{/if}
  <span class="clip" class:on={diving} aria-hidden="true">
  <span class="fig e-{emote}" class:windup style:transform="rotateY({diving ? yaw + 10 : bodyYaw}deg)">
    <span class="breath">
      {#each parts as p (p.k)}
        <span class="joint j-{p.k}" style:transform="translate3d({p.j.x * px}px,{p.j.y * px}px,0){p.k === 'head' ? ` rotateY(${hy}deg) rotateX(${-hp}deg)` : ''}">
          <span class="anim a-{p.k}">
            <span class="cub" style:width="{p.c.w * px}px" style:height="{p.c.h * px}px" style:transform="translate3d({(-p.c.w * px) / 2}px,{p.j.oy * px}px,0)">
              {#each p.base as f (f.name)}
                <span class="face {f.name}" style="{f.style};background-image:url({skin})">
                  {#if p.k === 'head' && f.name === 'front' && !still}
                    <i class="lid" style:left="{px}px" style:top="{4 * px}px" style:width="{2 * px}px" style:height="{px}px" style:background={lid}></i>
                    <i class="lid" style:left="{5 * px}px" style:top="{4 * px}px" style:width="{2 * px}px" style:height="{px}px" style:background={lid}></i>
                  {/if}
                </span>
              {/each}
              <span class="over">
                {#each p.over as f (f.name)}
                  <span class="face {f.name}" style="{f.style};background-image:url({skin})"></span>
                {/each}
              </span>
            </span>
          </span>
        </span>
      {/each}
      {#if cape}
        <span class="joint j-cape" style:transform="translate3d(0,{8 * px}px,{-2.5 * px}px)">
          <span class="anim a-cape">
            <span class="cub" style:width="{10 * px}px" style:height="{16 * px}px" style:transform="translate3d({-5 * px}px,0,0) rotateY(180deg)">
              {#each capeFaces as f (f.name)}
                <span class="face {f.name}" style="{f.style};background-image:url({cape})"></span>
              {/each}
            </span>
          </span>
        </span>
      {/if}
    </span>
  </span>
  </span>
</button>

<style>
  .char {
    position: relative;
    display: block;
    cursor: pointer;
    background: none;
  }
  .char:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 8px;
    border-radius: 8px;
  }
  .shadow {
    position: absolute;
    left: 50%;
    bottom: calc(var(--px) * -1);
    width: calc(var(--px) * 14);
    height: calc(var(--px) * 3);
    margin-left: calc(var(--px) * -7);
    border-radius: 50%;
    background: radial-gradient(closest-side, rgba(0, 0, 0, 0.55), transparent);
  }
  .clip {
    position: absolute;
    inset: 0;
    perspective: 1400px;
  }
  /* Кромка портала — чуть ниже ступней: всё, что ниже, скрыто (статичный clip-path, двигается только transform) */
  .clip.on {
    clip-path: inset(-400% -300% calc(var(--px) * -1.2) -300%);
  }
  .fig {
    position: absolute;
    inset: 0;
    transform-style: preserve-3d;
    transition: transform 0.9s var(--ease);
  }
  .breath,
  .joint,
  .anim,
  .cub,
  .over {
    position: absolute;
    transform-style: preserve-3d;
  }
  .breath {
    inset: 0;
  }
  .joint {
    left: 50%;
    top: 0;
    transition: transform 0.5s var(--ease);
  }
  .j-head {
    transition: transform 0.35s var(--ease);
  }
  .cub {
    left: 0;
    top: 0;
  }
  .over {
    inset: 0;
    transform: scale3d(1.125, 1.07, 1.25);
  }
  .j-head .over {
    transform: scale3d(1.125, 1.125, 1.125);
  }
  .face {
    position: absolute;
    image-rendering: pixelated;
    background-repeat: no-repeat;
    backface-visibility: hidden;
  }
  .lid {
    position: absolute;
    transform: scaleY(0);
    transform-origin: top;
    animation: blink 5.3s infinite;
  }

  /* Дыхание и лёгкое покачивание рук */
  .breath {
    animation: breathe 3.6s ease-in-out infinite;
  }
  .a-armR {
    transform-origin: 50% calc(var(--px) * 1);
    animation: swayR 3.6s ease-in-out infinite;
  }
  .a-armL {
    transform-origin: 50% calc(var(--px) * 1);
    animation: swayL 3.6s ease-in-out infinite;
  }
  .a-cape {
    transform-origin: 50% 0;
    transform: rotateX(-8deg);
    animation: cape 4.2s ease-in-out infinite;
  }
  /* Сидит на земле: ноги вперёд, корпус опущен на длину ноги, руки на коленях */
  .breath {
    transition: transform 0.6s var(--ease);
  }
  .sit .breath {
    animation: none;
    transform: translateY(calc(var(--px) * 10));
  }
  .sit .a-legR,
  .sit .a-legL {
    animation: none;
    transform: rotateX(86deg);
    transition: transform 0.6s var(--ease);
  }
  .sit .a-armR {
    animation: none;
    transform: rotateX(30deg) rotateZ(4deg);
  }
  .sit .a-armL {
    animation: none;
    transform: rotateX(30deg) rotateZ(-4deg);
  }
  .sit .a-cape {
    animation: none;
    transform: rotateX(-70deg);
  }
  .still .breath,
  .still .anim,
  .still .lid {
    animation: none !important;
  }

  /* Замах при наведении на «Играть» */
  .windup .a-armR {
    animation: none;
    transform: rotateX(150deg) rotateZ(14deg);
    transition: transform 0.35s var(--ease);
  }
  /* Эмоции. Конечности вращаются в своих суставах (плечо, бедро, шея), корпус — только сдвиг
     и поворот вокруг вертикали: наклон всей фигуры в перспективе разваливает кубоиды. */
  .a-legR,
  .a-legL,
  .a-head,
  .a-body {
    transform-origin: 0 0;
  }
  .e-wave .a-armR {
    animation: wave 1.4s ease-in-out;
  }
  .e-wave .anim.a-head {
    animation: tilt 1.4s ease-in-out;
  }
  .e-nod .anim.a-head {
    animation: nod 1.2s ease-in-out;
  }
  .e-look .anim.a-head {
    animation: look 1.6s ease-in-out;
  }
  /* шаг на месте, как в игре: рука против ноги */
  .e-walk .a-legR,
  .e-walk .a-armL {
    animation: swing 0.8s ease-in-out 2;
  }
  .e-walk .a-legL,
  .e-walk .a-armR {
    animation: swing 0.8s ease-in-out 2 reverse;
  }
  .e-walk .breath {
    animation: bob 0.4s ease-in-out 4;
  }
  /* потянулся: руки вверх, привстал на носки, голова назад */
  .e-stretch .a-armR {
    animation: reachR 2.2s ease-in-out;
  }
  .e-stretch .a-armL {
    animation: reachL 2.2s ease-in-out;
  }
  .e-stretch .anim.a-head {
    animation: upLook 2.2s ease-in-out;
  }
  .e-stretch {
    animation: tiptoe 2.2s ease-in-out;
  }
  /* «ура»: обе руки вверх дважды с подпрыгиванием */
  .e-cheer .a-armR {
    animation: cheerR 0.7s ease-in-out 2;
  }
  .e-cheer .a-armL {
    animation: cheerL 0.7s ease-in-out 2;
  }
  .e-cheer {
    animation: hop 0.7s var(--ease) 2;
  }
  /* танец: руки попеременно вверх, корпус покачивается */
  .e-dance .a-armR {
    animation: cheerR 0.5s ease-in-out 4;
  }
  .e-dance .a-armL {
    animation: cheerL 0.5s ease-in-out 4 0.25s;
  }
  .e-dance .a-legR {
    animation: kick 0.5s ease-in-out 4;
  }
  .e-dance .a-legL {
    animation: kick 0.5s ease-in-out 4 0.25s;
  }
  .e-dance {
    animation: groove 2s ease-in-out;
  }
  /* удар, как в игре: короткий взмах правой */
  .e-punch .a-armR {
    animation: punch 0.45s cubic-bezier(0.3, 0, 0.3, 1) 2;
  }
  /* пожал плечами */
  .e-shrug .a-armR {
    animation: shrugR 1.4s ease-in-out;
  }
  .e-shrug .a-armL {
    animation: shrugL 1.4s ease-in-out;
  }
  .e-shrug .anim.a-head {
    animation: tilt 1.4s ease-in-out;
  }
  .e-spin {
    animation: spin 1.2s var(--ease);
  }
  .e-spin .a-armR {
    animation: shrugR 1.2s ease-in-out;
  }
  .e-spin .a-armL {
    animation: shrugL 1.2s ease-in-out;
  }
  .e-hop {
    animation: hop 0.8s var(--ease);
  }
  .e-jump {
    animation: jump 2.2s var(--ease-in) forwards;
  }
  .e-jump .a-armR,
  .e-dive .a-armR {
    animation: diveArmR 2.6s ease-in-out forwards;
  }
  .e-jump .a-armL,
  .e-dive .a-armL {
    animation: diveArmL 2.6s ease-in-out forwards;
  }
  .e-dive .a-legR {
    animation: diveLegR 2.6s ease-in-out forwards;
  }
  .e-dive .a-legL {
    animation: diveLegL 2.6s ease-in-out forwards;
  }
  .e-dive {
    animation: dive 2.6s linear forwards;
  }
  /* «Спокойнее» (системное уменьшение движения, 28.11): руки чуть вверх, лёгкое приседание и плавный спуск сквозь кромку */
  .e-sink {
    animation: sink 2.6s linear forwards;
  }
  .e-sink .a-armR {
    animation: sinkArmR 2.6s ease-in-out forwards;
  }
  .e-sink .a-armL {
    animation: sinkArmL 2.6s ease-in-out forwards;
  }
  .portal .ring {
    position: absolute;
    left: 50%;
    bottom: calc(var(--px) * -2);
    width: calc(var(--px) * 20);
    height: calc(var(--px) * 5);
    margin-left: calc(var(--px) * -10);
    border-radius: 50%;
    border: 3px solid var(--ac);
    box-shadow:
      0 0 30px var(--ac),
      inset 0 0 30px var(--ac);
    animation: ring 2.6s var(--ease) both;
  }

  @keyframes breathe {
    0%,
    100% {
      transform: translateY(0);
    }
    50% {
      transform: translateY(calc(var(--px) * -0.25));
    }
  }
  @keyframes swayR {
    0%,
    100% {
      transform: rotateZ(2deg);
    }
    50% {
      transform: rotateZ(4deg) rotateX(3deg);
    }
  }
  @keyframes swayL {
    0%,
    100% {
      transform: rotateZ(-2deg);
    }
    50% {
      transform: rotateZ(-4deg) rotateX(-3deg);
    }
  }
  @keyframes cape {
    0%,
    100% {
      transform: rotateX(-8deg);
    }
    50% {
      transform: rotateX(-14deg);
    }
  }
  @keyframes blink {
    0%,
    95%,
    100% {
      transform: scaleY(0);
    }
    96.5% {
      transform: scaleY(1);
    }
  }
  @keyframes wave {
    0%,
    100% {
      transform: rotateX(0deg) rotateZ(2deg);
    }
    20%,
    80% {
      transform: rotateX(170deg) rotateZ(16deg);
    }
    35%,
    65% {
      transform: rotateX(170deg) rotateZ(34deg);
    }
    50% {
      transform: rotateX(170deg) rotateZ(16deg);
    }
  }
  @keyframes nod {
    0%,
    100% {
      transform: none;
    }
    30%,
    70% {
      transform: rotateX(-18deg);
    }
    50% {
      transform: rotateX(6deg);
    }
  }
  @keyframes look {
    0%,
    100% {
      transform: none;
    }
    30% {
      transform: rotateY(-40deg);
    }
    70% {
      transform: rotateY(40deg);
    }
  }
  /* rotate/translate/scale — отдельные свойства, чтобы не сбивать поворот корпуса из transform */
  @keyframes spin {
    from {
      rotate: y 0deg;
    }
    to {
      rotate: y 360deg;
    }
  }
  @keyframes hop {
    0%,
    100% {
      translate: 0 0;
    }
    40% {
      translate: 0 calc(var(--px) * -3);
    }
  }
  @keyframes jump {
    0% {
      translate: 0 0;
      opacity: 1;
    }
    25% {
      translate: 0 calc(var(--px) * -6);
      opacity: 1;
    }
    60% {
      translate: 0 calc(var(--px) * 2);
      scale: 0.6;
      opacity: 0.6;
    }
    100% {
      translate: 0 calc(var(--px) * 6);
      scale: 0.1;
      opacity: 0;
    }
  }
  /* Присел (руки назад) → прыжок вверх (руки вперёд-вверх) → падение сквозь кромку портала */
  @keyframes dive {
    0% {
      translate: 0 0;
      scale: 1;
      animation-timing-function: cubic-bezier(0.3, 0, 0.6, 1);
    }
    16% {
      translate: 0 calc(var(--px) * 1.2);
      scale: 1;
      animation-timing-function: cubic-bezier(0.2, 0.7, 0.4, 1);
    }
    40% {
      translate: 0 calc(var(--px) * -7);
      scale: 1.06;
      animation-timing-function: cubic-bezier(0.55, 0, 0.9, 0.4);
    }
    80% {
      translate: 0 calc(var(--px) * 40);
      scale: 1.08;
      opacity: 1;
    }
    100% {
      translate: 0 calc(var(--px) * 40);
      scale: 1.08;
      opacity: 0;
    }
  }
  @keyframes sink {
    0% {
      translate: 0 0;
      animation-timing-function: cubic-bezier(0.4, 0, 0.6, 1);
    }
    18% {
      translate: 0 calc(var(--px) * 0.8);
      animation-timing-function: cubic-bezier(0.45, 0, 0.75, 0.5);
    }
    82% {
      translate: 0 calc(var(--px) * 40);
      opacity: 1;
    }
    100% {
      translate: 0 calc(var(--px) * 40);
      opacity: 0;
    }
  }
  @keyframes sinkArmR {
    0% {
      transform: rotateX(0deg) rotateZ(2deg);
    }
    30%,
    100% {
      transform: rotateX(120deg) rotateZ(10deg);
    }
  }
  @keyframes sinkArmL {
    0% {
      transform: rotateX(0deg) rotateZ(-2deg);
    }
    30%,
    100% {
      transform: rotateX(120deg) rotateZ(-10deg);
    }
  }
  @keyframes diveArmR {
    0% {
      transform: rotateX(0deg) rotateZ(2deg);
    }
    16% {
      transform: rotateX(-45deg) rotateZ(4deg);
    }
    40%,
    100% {
      transform: rotateX(170deg) rotateZ(14deg);
    }
  }
  @keyframes diveArmL {
    0% {
      transform: rotateX(0deg) rotateZ(-2deg);
    }
    16% {
      transform: rotateX(-45deg) rotateZ(-4deg);
    }
    40%,
    100% {
      transform: rotateX(170deg) rotateZ(-14deg);
    }
  }
  @keyframes diveLegR {
    0%,
    16% {
      transform: none;
    }
    40%,
    100% {
      transform: rotateX(18deg) rotateZ(6deg);
    }
  }
  @keyframes diveLegL {
    0%,
    16% {
      transform: none;
    }
    40%,
    100% {
      transform: rotateX(-14deg) rotateZ(-6deg);
    }
  }
  @keyframes swing {
    0%,
    100% {
      transform: none;
    }
    25% {
      transform: rotateX(-30deg);
    }
    75% {
      transform: rotateX(30deg);
    }
  }
  @keyframes bob {
    0%,
    100% {
      transform: translateY(0);
    }
    50% {
      transform: translateY(calc(var(--px) * -0.5));
    }
  }
  @keyframes tilt {
    0%,
    100% {
      transform: none;
    }
    25%,
    75% {
      transform: rotateZ(9deg);
    }
  }
  @keyframes upLook {
    0%,
    100% {
      transform: none;
    }
    35%,
    70% {
      transform: rotateX(16deg);
    }
  }
  @keyframes reachR {
    0%,
    100% {
      transform: rotateX(0deg) rotateZ(2deg);
    }
    35%,
    70% {
      transform: rotateX(172deg) rotateZ(12deg);
    }
  }
  @keyframes reachL {
    0%,
    100% {
      transform: rotateX(0deg) rotateZ(-2deg);
    }
    35%,
    70% {
      transform: rotateX(172deg) rotateZ(-12deg);
    }
  }
  @keyframes tiptoe {
    0%,
    100% {
      translate: 0 0;
    }
    35%,
    70% {
      translate: 0 calc(var(--px) * -0.8);
    }
  }
  @keyframes cheerR {
    0%,
    100% {
      transform: rotateX(0deg) rotateZ(2deg);
    }
    45% {
      transform: rotateX(165deg) rotateZ(24deg);
    }
  }
  @keyframes cheerL {
    0%,
    100% {
      transform: rotateX(0deg) rotateZ(-2deg);
    }
    45% {
      transform: rotateX(165deg) rotateZ(-24deg);
    }
  }
  @keyframes kick {
    0%,
    100% {
      transform: none;
    }
    45% {
      transform: rotateX(24deg);
    }
  }
  @keyframes groove {
    0%,
    100% {
      rotate: y 0deg;
      translate: 0 0;
    }
    25% {
      rotate: y 18deg;
      translate: 0 calc(var(--px) * -0.6);
    }
    50% {
      translate: 0 0;
    }
    75% {
      rotate: y -18deg;
      translate: 0 calc(var(--px) * -0.6);
    }
  }
  @keyframes punch {
    0%,
    100% {
      transform: rotateX(0deg) rotateY(0deg) rotateZ(2deg);
    }
    35% {
      transform: rotateX(95deg) rotateY(6deg) rotateZ(4deg);
    }
  }
  @keyframes shrugR {
    0%,
    100% {
      transform: rotateZ(2deg);
    }
    30%,
    70% {
      transform: rotateZ(55deg) rotateX(20deg);
    }
  }
  @keyframes shrugL {
    0%,
    100% {
      transform: rotateZ(-2deg);
    }
    30%,
    70% {
      transform: rotateZ(-55deg) rotateX(20deg);
    }
  }
  @keyframes ring {
    0% {
      transform: scale(0);
      opacity: 0;
    }
    30% {
      transform: scale(1);
      opacity: 1;
    }
    80% {
      transform: scale(1.1);
      opacity: 1;
    }
    100% {
      transform: scale(0);
      opacity: 0;
    }
  }
</style>
