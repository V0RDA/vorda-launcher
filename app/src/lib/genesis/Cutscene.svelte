<script lang="ts">
  // Катсцена как в игре: кадр 21:9 с полосами, камера едет (наезд, отъезд, панорама, подъём), титры, вспышки,
  // тряска и звук каждого плана. Сцена — своя (небо, слои гор/пещеры, туман) + модель существа из проекта.
  // В моде те же планы проигрывает Genesis Runtime: камера по точкам, затемнение, титры (mod/genesis: GenesisCutscene).
  import Creature3D from './Creature3D.svelte';
  import { playSound } from './sfx';
  import type { GCutscene, GCreature, GNpc } from './types';

  let { scene, cast, horror = false, onclose }: { scene: GCutscene; cast: (GCreature | GNpc)[]; horror?: boolean; onclose?: () => void } = $props();

  let i = $state(-1);
  let playing = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;
  const shot = $derived(i >= 0 ? scene.shots[i] : null);
  const actor = $derived(shot?.focus ? cast.find((c) => c.id === shot.focus) : null);
  const lastActor = $derived.by(() => {
    for (let k = i; k >= 0; k--) { const f = scene.shots[k]?.focus; if (f) return cast.find((c) => c.id === f) ?? null; }
    // афиша до запуска: первый, кто появится в сцене
    const first = scene.shots.find((x) => x.focus)?.focus;
    return first ? (cast.find((c) => c.id === first) ?? null) : null;
  });
  const shown = $derived(actor ?? lastActor);

  function play() {
    stop();
    playing = true;
    next(0);
  }
  function next(k: number) {
    if (k >= scene.shots.length) {
      playing = false;
      timer = setTimeout(() => (i = -1), 900);
      return;
    }
    i = k;
    const s = scene.shots[k];
    if (s.sound) playSound(s.sound, undefined, { force: true, volume: 0.8 });
    timer = setTimeout(() => next(k + 1), s.dur * 1000);
  }
  function stop() {
    if (timer) clearTimeout(timer);
    timer = null;
    playing = false;
  }
  $effect(() => () => stop());
  const anim = $derived(shot?.shake ? 'roar' : shot?.focus ? (actor && 'role' in actor && actor.role === 'boss' ? 'roar' : 'attack') : 'idle');
</script>

<div class="cs" class:horror>
  <div class="frame" class:shake={!!shot?.shake} style:--shake="{(shot?.shake ?? 0) * 6}px">
    <div class="cam {shot?.camera?.move ?? 'static'}" style:--dur="{shot?.dur ?? 2}s">
      {#key i}
        <div class="sky"></div>
      {/key}
      <div class="far l1"></div>
      <div class="far l2"></div>
      <div class="mid"></div>
      <div class="light"></div>
      <div class="dust"></div>
      {#if shown?.geometry && shown.animations}
        <div class="actor" class:on={!!actor}>
          {#key i}<Creature3D geometry={shown.geometry} animations={shown.animations} anim={anim} size={360} spin={false} yaw={-12} shadow={false} />{/key}
        </div>
      {/if}
      <div class="fog"></div>
    </div>
    {#if scene.letterbox !== false}<div class="bar t"></div><div class="bar b"></div>{/if}
    {#key i}
      {#if shot?.fade === 'in'}<div class="fade in" style:--dur="{shot.dur}s"></div>{/if}
      {#if shot?.fade === 'out'}<div class="fade out" style:--dur="{shot.dur}s"></div>{/if}
      {#if shot?.fade === 'flash'}<div class="flash"></div>{/if}
      {#if shot?.text}<div class="text">{shot.text}</div>{/if}
      {#if shot?.title}<div class="title"><b class="disp">{shot.title}</b>{#if shot.subtitle}<span>{shot.subtitle}</span>{/if}</div>
      {:else if shot?.subtitle}<div class="subt">{shot.subtitle}</div>{/if}
    {/key}
    {#if !playing && i < 0}
      <button class="play" onclick={play} aria-label="Смотреть катсцену «{scene.name.ru}»">
        <span class="pi">▶</span><span><b>{scene.name.ru}</b><em>{scene.shots.length} планов · {scene.shots.reduce((n, s) => n + s.dur, 0).toFixed(0)} с · звук</em></span>
      </button>
    {/if}
    <div class="prog">{#each scene.shots as s, k (k)}<span class:done={k < i} class:cur={k === i} style:flex={s.dur}></span>{/each}</div>
  </div>
  {#if onclose}<button class="btn x" onclick={onclose}>Закрыть</button>{/if}
</div>

<style>
  .cs {
    display: grid;
    gap: 10px;
  }
  .frame {
    position: relative;
    width: 100%;
    max-width: 1040px;
    justify-self: center;
    aspect-ratio: 21 / 9;
    border-radius: var(--r2);
    overflow: hidden;
    background: #05060a;
    box-shadow: 0 24px 60px -24px rgba(0, 0, 0, 0.9), inset 0 0 0 1px rgba(255, 255, 255, 0.06);
  }
  .cam {
    position: absolute;
    inset: -8%;
    transform-origin: 50% 60%;
  }
  .cam.push { animation: push var(--dur) ease-in-out both; }
  .cam.pull { animation: pull var(--dur) ease-out both; }
  .cam.pan { animation: pan var(--dur) linear both; }
  .cam.rise { animation: rise var(--dur) ease-out both; }
  .cam.orbit { animation: pan var(--dur) ease-in-out both alternate; }
  .sky {
    position: absolute;
    inset: 0;
    background: radial-gradient(80% 60% at 70% 20%, rgba(255, 210, 173, 0.25), transparent 60%), linear-gradient(180deg, #0f1a2a 0%, #2a3048 45%, #5a4a4a 70%, #1a1418 100%);
  }
  /* дальние горы: два слоя с воздушной перспективой */
  .far {
    position: absolute;
    left: -5%;
    right: -5%;
    bottom: 22%;
    height: 46%;
  }
  .far.l1 {
    background: linear-gradient(180deg, #3a3e58, #262a40);
    opacity: 0.75;
    clip-path: polygon(0 70%, 9% 38%, 16% 52%, 27% 14%, 36% 44%, 46% 30%, 55% 58%, 66% 22%, 76% 48%, 86% 30%, 100% 56%, 100% 100%, 0 100%);
  }
  .far.l2 {
    bottom: 16%;
    height: 34%;
    background: linear-gradient(180deg, #1c1f30, #12141f);
    clip-path: polygon(0 60%, 12% 30%, 22% 50%, 34% 26%, 47% 56%, 58% 36%, 71% 62%, 82% 34%, 92% 50%, 100% 40%, 100% 100%, 0 100%);
  }
  .light {
    position: absolute;
    left: 50%;
    top: -10%;
    width: 46%;
    height: 110%;
    transform: translateX(-50%);
    background: linear-gradient(180deg, rgba(255, 226, 190, 0.28), rgba(255, 226, 190, 0.06) 70%, transparent);
    clip-path: polygon(42% 0, 58% 0, 100% 100%, 0 100%);
    filter: blur(14px);
    mix-blend-mode: screen;
    animation: breathe 5s ease-in-out infinite;
  }
  .dust {
    position: absolute;
    inset: 0;
    background-image: radial-gradient(1.5px 1.5px at 20% 30%, rgba(255, 240, 220, 0.6), transparent), radial-gradient(1px 1px at 60% 70%, rgba(255, 240, 220, 0.5), transparent), radial-gradient(1.5px 1.5px at 80% 20%, rgba(255, 240, 220, 0.4), transparent), radial-gradient(1px 1px at 40% 55%, rgba(255, 240, 220, 0.5), transparent), radial-gradient(1px 1px at 70% 40%, rgba(255, 240, 220, 0.4), transparent);
    background-size: 340px 240px;
    animation: drift 24s linear infinite;
    opacity: 0.7;
  }
  .horror .far.l1 { background: linear-gradient(180deg, #1a0c10, #0c0608); opacity: 0.9; }
  .horror .far.l2 { background: #070405; }
  .horror .light { background: linear-gradient(180deg, rgba(200, 220, 255, 0.16), rgba(200, 220, 255, 0.03) 70%, transparent); }
  .horror .dust { opacity: 0.35; }
  @keyframes breathe { 50% { opacity: 0.7; } }
  @keyframes drift { to { background-position: 340px -240px; } }
  .mid {
    position: absolute;
    left: -10%;
    right: -10%;
    bottom: 0;
    height: 34%;
    background: repeating-linear-gradient(90deg, #0b0c12 0 38px, #0e1018 38px 70px, #0a0b10 70px 96px);
    clip-path: polygon(0 40%, 8% 25%, 18% 38%, 30% 18%, 44% 34%, 58% 22%, 70% 36%, 84% 20%, 100% 32%, 100% 100%, 0 100%);
  }
  .actor {
    position: absolute;
    left: 50%;
    bottom: 12%;
    transform: translateX(-50%) scale(0.7);
    opacity: 0.25;
    filter: brightness(0.35);
    transition:
      opacity 0.9s,
      transform 1.4s var(--ease),
      filter 0.9s;
  }
  .actor.on {
    opacity: 1;
    transform: translateX(-50%) scale(1);
    filter: none;
  }
  .fog {
    position: absolute;
    inset: 0;
    background: linear-gradient(0deg, rgba(160, 170, 190, 0.18), transparent 45%);
    pointer-events: none;
  }
  .horror .sky {
    background: radial-gradient(60% 50% at 50% 30%, rgba(120, 10, 20, 0.35), transparent 70%), linear-gradient(180deg, #050304 0%, #120809 50%, #1a0a0c 100%);
  }
  .horror .mid {
    background: repeating-linear-gradient(90deg, #070506 0 30px, #0b0708 30px 60px);
    clip-path: polygon(0 0, 100% 0, 100% 24%, 82% 34%, 64% 20%, 46% 36%, 30% 22%, 14% 32%, 0 18%);
    top: 0;
    bottom: auto;
    height: 36%;
  }
  .horror .fog {
    background: radial-gradient(70% 60% at 50% 70%, transparent 30%, rgba(0, 0, 0, 0.85)), linear-gradient(0deg, rgba(90, 20, 30, 0.25), transparent 50%);
  }
  .bar {
    position: absolute;
    left: 0;
    right: 0;
    height: 11%;
    background: #000;
    z-index: 3;
  }
  .bar.t { top: 0; }
  .bar.b { bottom: 0; }
  .fade {
    position: absolute;
    inset: 0;
    background: #000;
    z-index: 2;
  }
  .fade.in { animation: fadeOut var(--dur) ease-out both; }
  .fade.out { animation: fadeIn var(--dur) ease-in both; }
  .flash {
    position: absolute;
    inset: 0;
    z-index: 4;
    background: #fff;
    animation: flash 0.5s ease-out both;
  }
  .horror .flash { background: #ff2030; mix-blend-mode: screen; }
  .text {
    position: absolute;
    left: 0;
    right: 0;
    top: 42%;
    z-index: 4;
    text-align: center;
    font-size: clamp(15px, 2vw, 22px);
    font-style: italic;
    color: #f4f2ee;
    text-shadow: 0 2px 18px #000;
    animation: textIn 1.6s ease-out both;
  }
  .title {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 18%;
    z-index: 4;
    display: grid;
    justify-items: center;
    gap: 6px;
    animation: titleIn 1.4s var(--ease-in) both;
  }
  .title b {
    font-size: clamp(24px, 3.6vw, 44px);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: #fff;
    text-shadow: 0 0 30px rgba(242, 163, 108, 0.6), 0 2px 0 #000;
  }
  .horror .title b {
    color: #ffe6e6;
    text-shadow: 0 0 28px rgba(255, 30, 50, 0.8), 2px 0 0 rgba(255, 0, 40, 0.6), -2px 0 0 rgba(0, 200, 255, 0.25);
  }
  .title span,
  .subt {
    font-size: 14px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--ink-2);
  }
  .subt {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 16%;
    z-index: 4;
    text-align: center;
    letter-spacing: 0.04em;
    text-transform: none;
    animation: textIn 1.2s ease-out both;
  }
  .shake { animation: shake 0.12s linear infinite; }
  .play {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 14px;
    background: radial-gradient(closest-side, rgba(0, 0, 0, 0.2), rgba(0, 0, 0, 0.6));
    color: #fff;
    text-align: left;
  }
  .pi {
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.12);
    border: 1px solid rgba(255, 255, 255, 0.3);
    font-size: 20px;
    transition: transform var(--t-el) var(--ease), background var(--t-el);
  }
  .play:hover .pi { transform: scale(1.1); background: var(--ac); color: var(--ac-ink); }
  .play b { display: block; font-size: 16px; }
  .play em { font-style: normal; font-size: 12px; color: var(--ink-3); }
  .prog {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 6px;
    z-index: 6;
    display: flex;
    gap: 4px;
  }
  .prog span {
    height: 2px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.18);
  }
  .prog .done { background: rgba(255, 255, 255, 0.7); }
  .prog .cur { background: var(--ac); }
  .x { justify-self: end; }
  @keyframes push { from { transform: scale(1); } to { transform: scale(1.18); } }
  @keyframes pull { from { transform: scale(1.22); } to { transform: scale(1); } }
  @keyframes pan { from { transform: translateX(3%); } to { transform: translateX(-3%); } }
  @keyframes rise { from { transform: translateY(6%) scale(1.06); } to { transform: translateY(-2%) scale(1.1); } }
  @keyframes fadeOut { from { opacity: 1; } to { opacity: 0; } }
  @keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } }
  @keyframes flash { from { opacity: 0.95; } to { opacity: 0; } }
  @keyframes textIn { from { opacity: 0; letter-spacing: 0.3em; filter: blur(6px); } to { opacity: 1; } }
  @keyframes titleIn { from { opacity: 0; transform: scale(1.15); filter: blur(10px); } }
  @keyframes shake {
    0% { transform: translate(0, 0); }
    25% { transform: translate(var(--shake), calc(var(--shake) * -0.5)); }
    50% { transform: translate(calc(var(--shake) * -0.6), calc(var(--shake) * 0.4)); }
    75% { transform: translate(calc(var(--shake) * 0.4), var(--shake)); }
  }
</style>
