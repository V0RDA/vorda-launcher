// VORDA Genesis — звуки СИНТЕЗОМ: никаких скачанных файлов. Звук — рецепт (слои генераторов с огибающими,
// сдвигом высоты, фильтрами, дрожанием, перегрузом и эхом). Один и тот же алгоритм играет превью в лаунчере
// (WebAudio из готовых отсчётов) и звук в игре (mod/genesis: GenesisSynth.java → буфер OpenAL).
// Копия — app/src/lib/genesis/sound.mjs (тест сверяет). Правка — здесь, затем `node app/tools/sync-genesis.mjs`.
//
// Рецепт: { len (с, ≤ 6), gain, drive (0–1), echo: { time, feedback, mix }, layers: [ {
//   wave: 'sine'|'square'|'saw'|'tri'|'noise'|'pink', f: [начало, конец] Гц, at (с старта), dur, a (атака), r (затухание, доля),
//   gain, curve ('exp'|'lin'), vib: [частота, глубина в полутонах], trem: [частота, глубина 0–1], lp (Гц), hp (Гц), bp: [Гц, q] } ] }

export const SOUND_LIMITS = Object.freeze({ len: 6, layers: 8, rate: 22050 });

/** Готовые звуки VORDA. ИИ берёт их по имени или собирает свой рецепт в пределах. */
export const SOUND_PRESETS = Object.freeze({
  heartbeat: { len: 1.1, gain: 0.9, layers: [
    { wave: 'sine', f: [62, 44], at: 0, dur: 0.18, a: 0.005, gain: 1, lp: 180 },
    { wave: 'sine', f: [56, 40], at: 0.26, dur: 0.2, a: 0.005, gain: 0.75, lp: 160 },
  ] },
  whisper: { len: 2.2, gain: 0.55, echo: { time: 0.19, feedback: 0.35, mix: 0.35 }, layers: [
    { wave: 'noise', at: 0, dur: 2.0, a: 0.4, gain: 0.8, bp: [1800, 6], trem: [7.5, 0.7] },
    { wave: 'noise', at: 0.3, dur: 1.4, a: 0.3, gain: 0.5, bp: [3200, 9], trem: [5.2, 0.8] },
  ] },
  screech: { len: 1.3, gain: 0.7, drive: 0.5, echo: { time: 0.11, feedback: 0.3, mix: 0.25 }, layers: [
    { wave: 'saw', f: [1400, 520], at: 0, dur: 1.1, a: 0.02, gain: 0.7, vib: [11, 0.8], bp: [1500, 2] },
    { wave: 'square', f: [1900, 700], at: 0.02, dur: 0.9, a: 0.02, gain: 0.3, vib: [13, 1.2], lp: 3000 },
    { wave: 'noise', at: 0, dur: 0.5, a: 0.01, gain: 0.3, hp: 2500 },
  ] },
  growl: { len: 1.4, gain: 0.85, drive: 0.6, layers: [
    { wave: 'saw', f: [92, 70], at: 0, dur: 1.3, a: 0.08, gain: 0.8, trem: [23, 0.6], lp: 420 },
    { wave: 'noise', at: 0, dur: 1.2, a: 0.1, gain: 0.4, bp: [260, 3], trem: [17, 0.5] },
  ] },
  roar: { len: 2.6, gain: 1, drive: 0.7, echo: { time: 0.23, feedback: 0.4, mix: 0.35 }, layers: [
    { wave: 'saw', f: [140, 62], at: 0, dur: 2.4, a: 0.12, gain: 0.9, trem: [19, 0.4], vib: [4, 0.5], lp: 700 },
    { wave: 'square', f: [70, 38], at: 0.05, dur: 2.3, a: 0.15, gain: 0.5, lp: 300 },
    { wave: 'noise', at: 0, dur: 2.2, a: 0.1, gain: 0.5, bp: [480, 2] },
  ] },
  drone: { len: 5, gain: 0.5, echo: { time: 0.41, feedback: 0.5, mix: 0.4 }, layers: [
    { wave: 'saw', f: [55, 55], at: 0, dur: 5, a: 1.5, gain: 0.5, lp: 260, vib: [0.2, 0.3] },
    { wave: 'saw', f: [55.8, 55.8], at: 0, dur: 5, a: 1.8, gain: 0.5, lp: 240 },
    { wave: 'sine', f: [27.5, 27.5], at: 0, dur: 5, a: 2, gain: 0.6 },
    { wave: 'pink', at: 0.5, dur: 4.5, a: 2, gain: 0.25, bp: [900, 4], trem: [0.3, 0.6] },
  ] },
  creak: { len: 1.2, gain: 0.6, layers: [
    { wave: 'saw', f: [180, 120], at: 0, dur: 1.1, a: 0.05, gain: 0.6, trem: [31, 0.9], bp: [700, 4] },
    { wave: 'noise', at: 0, dur: 1.0, a: 0.05, gain: 0.2, bp: [1200, 8], trem: [29, 1] },
  ] },
  footstep: { len: 0.35, gain: 0.7, layers: [
    { wave: 'noise', at: 0, dur: 0.12, a: 0.002, gain: 0.8, lp: 900 },
    { wave: 'sine', f: [90, 50], at: 0, dur: 0.1, a: 0.002, gain: 0.6 },
  ] },
  jumpscare: { len: 1.8, gain: 1, drive: 0.8, echo: { time: 0.07, feedback: 0.45, mix: 0.3 }, layers: [
    { wave: 'saw', f: [880, 830], at: 0, dur: 1.4, a: 0.003, gain: 0.6, vib: [17, 1.5] },
    { wave: 'saw', f: [933, 870], at: 0, dur: 1.4, a: 0.003, gain: 0.5, vib: [15, 1.2] },
    { wave: 'square', f: [60, 40], at: 0, dur: 1.2, a: 0.003, gain: 0.7, lp: 250 },
    { wave: 'noise', at: 0, dur: 0.8, a: 0.002, gain: 0.6, hp: 1800 },
  ] },
  chime: { len: 1.6, gain: 0.6, echo: { time: 0.17, feedback: 0.3, mix: 0.3 }, layers: [
    { wave: 'sine', f: [1568, 1568], at: 0, dur: 1.4, a: 0.003, gain: 0.6 },
    { wave: 'sine', f: [2349, 2349], at: 0, dur: 0.9, a: 0.003, gain: 0.35 },
    { wave: 'sine', f: [3136, 3136], at: 0.06, dur: 0.6, a: 0.003, gain: 0.2 },
  ] },
  copper_hit: { len: 0.7, gain: 0.7, layers: [
    { wave: 'tri', f: [420, 380], at: 0, dur: 0.6, a: 0.002, gain: 0.6 },
    { wave: 'sine', f: [1130, 1100], at: 0, dur: 0.4, a: 0.002, gain: 0.35 },
    { wave: 'noise', at: 0, dur: 0.05, a: 0.001, gain: 0.5, hp: 2000 },
  ] },
  glass_hit: { len: 0.8, gain: 0.55, layers: [
    { wave: 'sine', f: [2637, 2600], at: 0, dur: 0.7, a: 0.001, gain: 0.5 },
    { wave: 'sine', f: [3951, 3900], at: 0, dur: 0.4, a: 0.001, gain: 0.3 },
    { wave: 'noise', at: 0, dur: 0.06, a: 0.001, gain: 0.4, hp: 4000 },
  ] },
  magic_cast: { len: 1.4, gain: 0.6, echo: { time: 0.13, feedback: 0.35, mix: 0.35 }, layers: [
    { wave: 'sine', f: [300, 1200], at: 0, dur: 0.9, a: 0.1, gain: 0.5, vib: [6, 0.4], curve: 'exp' },
    { wave: 'tri', f: [600, 2400], at: 0.05, dur: 0.8, a: 0.1, gain: 0.25, curve: 'exp' },
    { wave: 'pink', at: 0, dur: 1.0, a: 0.3, gain: 0.25, bp: [3000, 3] },
  ] },
  boss_horn: { len: 3.2, gain: 0.9, drive: 0.3, echo: { time: 0.31, feedback: 0.45, mix: 0.4 }, layers: [
    { wave: 'saw', f: [73.4, 73.4], at: 0, dur: 3.0, a: 0.4, gain: 0.6, lp: 900, vib: [5, 0.15] },
    { wave: 'saw', f: [110, 110], at: 0, dur: 3.0, a: 0.5, gain: 0.45, lp: 1100 },
    { wave: 'square', f: [36.7, 36.7], at: 0, dur: 3.0, a: 0.6, gain: 0.4, lp: 200 },
  ] },
  ambient_cave: { len: 4.5, gain: 0.45, echo: { time: 0.53, feedback: 0.55, mix: 0.5 }, layers: [
    { wave: 'pink', at: 0, dur: 4.5, a: 1.5, gain: 0.4, lp: 400 },
    { wave: 'sine', f: [880, 860], at: 1.2, dur: 0.25, a: 0.002, gain: 0.25 },
    { wave: 'sine', f: [1174, 1150], at: 2.9, dur: 0.2, a: 0.002, gain: 0.18 },
  ] },
  ui_pop: { len: 0.25, gain: 0.5, layers: [{ wave: 'sine', f: [520, 880], at: 0, dur: 0.12, a: 0.003, gain: 0.6, curve: 'exp' }] },
  forge: { len: 0.9, gain: 0.6, layers: [
    { wave: 'tri', f: [700, 640], at: 0, dur: 0.6, a: 0.001, gain: 0.5 },
    { wave: 'sine', f: [1760, 1700], at: 0, dur: 0.5, a: 0.001, gain: 0.3 },
    { wave: 'noise', at: 0, dur: 0.12, a: 0.001, gain: 0.6, bp: [3000, 1.5] },
  ] },
  // 30.11 (владелец: «новые звуки прям все: появление и любые звуки»): боссы, атаки, существа, машины, награды.
  boss_spawn: { len: 4.5, gain: 1, drive: 0.4, echo: { time: 0.37, feedback: 0.5, mix: 0.45 }, layers: [
    { wave: 'pink', at: 0, dur: 2.6, a: 2.2, gain: 0.55, lp: 500 },
    { wave: 'saw', f: [36, 55], at: 0, dur: 2.6, a: 2.0, gain: 0.5, lp: 300, curve: 'exp' },
    { wave: 'noise', at: 2.55, dur: 0.6, a: 0.002, gain: 0.8, lp: 1400 },
    { wave: 'sine', f: [70, 38], at: 2.55, dur: 1.2, a: 0.003, gain: 1, lp: 220 },
    { wave: 'saw', f: [73.4, 73.4], at: 2.7, dur: 1.7, a: 0.15, gain: 0.5, lp: 900, vib: [5, 0.2] },
    { wave: 'saw', f: [110, 110], at: 2.75, dur: 1.6, a: 0.2, gain: 0.4, lp: 1000 },
  ] },
  boss_death: { len: 5, gain: 1, drive: 0.5, echo: { time: 0.29, feedback: 0.5, mix: 0.45 }, layers: [
    { wave: 'saw', f: [180, 40], at: 0, dur: 2.2, a: 0.05, gain: 0.8, trem: [17, 0.5], lp: 800 },
    { wave: 'noise', at: 0.1, dur: 1.6, a: 0.05, gain: 0.5, bp: [420, 2] },
    { wave: 'noise', at: 2.0, dur: 0.9, a: 0.002, gain: 0.9, lp: 1200 },
    { wave: 'sine', f: [60, 30], at: 2.0, dur: 1.4, a: 0.003, gain: 1, lp: 180 },
    { wave: 'sine', f: [1046, 1046], at: 3.2, dur: 1.6, a: 0.01, gain: 0.25 },
    { wave: 'sine', f: [1568, 1568], at: 3.35, dur: 1.5, a: 0.01, gain: 0.2 },
  ] },
  boss_phase: { len: 2.6, gain: 1, drive: 0.4, echo: { time: 0.21, feedback: 0.45, mix: 0.4 }, layers: [
    { wave: 'pink', at: 0, dur: 1.1, a: 1.0, gain: 0.5, bp: [700, 1.5] },
    { wave: 'saw', f: [55, 110], at: 0, dur: 1.1, a: 1.0, gain: 0.4, lp: 600, curve: 'exp' },
    { wave: 'noise', at: 1.1, dur: 0.35, a: 0.002, gain: 0.8, lp: 1800 },
    { wave: 'sine', f: [90, 45], at: 1.1, dur: 0.9, a: 0.002, gain: 0.9, lp: 200 },
    { wave: 'square', f: [220, 210], at: 1.15, dur: 1.2, a: 0.05, gain: 0.2, lp: 800, vib: [6, 0.4] },
  ] },
  shockwave: { len: 1.6, gain: 1, drive: 0.5, echo: { time: 0.15, feedback: 0.35, mix: 0.3 }, layers: [
    { wave: 'sine', f: [110, 32], at: 0, dur: 0.9, a: 0.002, gain: 1, lp: 260 },
    { wave: 'noise', at: 0, dur: 0.7, a: 0.002, gain: 0.7, lp: 900 },
    { wave: 'pink', at: 0.05, dur: 1.2, a: 0.05, gain: 0.35, bp: [300, 1] },
  ] },
  laser: { len: 1.2, gain: 0.6, drive: 0.3, layers: [
    { wave: 'saw', f: [2400, 600], at: 0, dur: 0.35, a: 0.002, gain: 0.5, curve: 'exp', lp: 5000 },
    { wave: 'square', f: [180, 180], at: 0.1, dur: 1.0, a: 0.05, gain: 0.35, trem: [40, 0.5], lp: 2400 },
    { wave: 'sine', f: [1200, 1260], at: 0.1, dur: 1.0, a: 0.05, gain: 0.25, vib: [30, 0.5] },
  ] },
  thunder: { len: 4, gain: 1, echo: { time: 0.43, feedback: 0.55, mix: 0.5 }, layers: [
    { wave: 'noise', at: 0, dur: 0.25, a: 0.001, gain: 1, hp: 1200 },
    { wave: 'noise', at: 0.05, dur: 3.2, a: 0.05, gain: 0.8, lp: 320, trem: [3, 0.6] },
    { wave: 'sine', f: [55, 30], at: 0.05, dur: 3.0, a: 0.1, gain: 0.7, lp: 150 },
  ] },
  portal: { len: 3, gain: 0.7, echo: { time: 0.19, feedback: 0.45, mix: 0.4 }, layers: [
    { wave: 'sine', f: [200, 900], at: 0, dur: 2.6, a: 0.6, gain: 0.45, vib: [7, 1.2], curve: 'exp' },
    { wave: 'tri', f: [300, 1350], at: 0.1, dur: 2.5, a: 0.6, gain: 0.25, vib: [5, 0.8], curve: 'exp' },
    { wave: 'pink', at: 0, dur: 2.8, a: 0.8, gain: 0.3, bp: [1800, 2], trem: [6, 0.5] },
  ] },
  spawn_poof: { len: 0.7, gain: 0.55, layers: [
    { wave: 'noise', at: 0, dur: 0.35, a: 0.01, gain: 0.6, bp: [900, 1.2] },
    { wave: 'sine', f: [300, 700], at: 0, dur: 0.2, a: 0.005, gain: 0.4, curve: 'exp' },
  ] },
  summon: { len: 2.4, gain: 0.8, drive: 0.3, echo: { time: 0.27, feedback: 0.45, mix: 0.4 }, layers: [
    { wave: 'saw', f: [55, 55], at: 0, dur: 2.2, a: 0.5, gain: 0.4, lp: 500 },
    { wave: 'saw', f: [65.4, 65.4], at: 0.15, dur: 2.0, a: 0.5, gain: 0.35, lp: 500 },
    { wave: 'saw', f: [77.8, 77.8], at: 0.3, dur: 1.9, a: 0.5, gain: 0.3, lp: 500 },
    { wave: 'noise', at: 1.6, dur: 0.6, a: 0.01, gain: 0.5, bp: [600, 2] },
  ] },
  machine_hum: { len: 4, gain: 0.5, layers: [
    { wave: 'square', f: [60, 60], at: 0, dur: 4, a: 0.3, gain: 0.35, lp: 400, trem: [8, 0.3] },
    { wave: 'saw', f: [120, 120], at: 0, dur: 4, a: 0.3, gain: 0.2, lp: 700 },
    { wave: 'noise', at: 0.5, dur: 0.06, a: 0.001, gain: 0.4, bp: [2500, 3] },
    { wave: 'noise', at: 1.5, dur: 0.06, a: 0.001, gain: 0.4, bp: [2500, 3] },
    { wave: 'noise', at: 2.5, dur: 0.06, a: 0.001, gain: 0.4, bp: [2500, 3] },
    { wave: 'noise', at: 3.5, dur: 0.06, a: 0.001, gain: 0.4, bp: [2500, 3] },
  ] },
  steam: { len: 1.6, gain: 0.5, layers: [
    { wave: 'noise', at: 0, dur: 1.5, a: 0.02, gain: 0.7, hp: 3000 },
    { wave: 'noise', at: 0, dur: 0.4, a: 0.005, gain: 0.4, bp: [1500, 2] },
  ] },
  electric_zap: { len: 0.8, gain: 0.6, drive: 0.6, layers: [
    { wave: 'square', f: [1800, 300], at: 0, dur: 0.12, a: 0.001, gain: 0.5 },
    { wave: 'square', f: [2200, 400], at: 0.15, dur: 0.1, a: 0.001, gain: 0.45 },
    { wave: 'noise', at: 0, dur: 0.5, a: 0.001, gain: 0.4, hp: 4000, trem: [50, 0.8] },
  ] },
  victory: { len: 2.4, gain: 0.7, echo: { time: 0.17, feedback: 0.35, mix: 0.3 }, layers: [
    { wave: 'tri', f: [523, 523], at: 0, dur: 0.22, a: 0.005, gain: 0.5 },
    { wave: 'tri', f: [659, 659], at: 0.18, dur: 0.22, a: 0.005, gain: 0.5 },
    { wave: 'tri', f: [784, 784], at: 0.36, dur: 0.22, a: 0.005, gain: 0.5 },
    { wave: 'tri', f: [1046, 1046], at: 0.54, dur: 1.4, a: 0.005, gain: 0.55 },
    { wave: 'sine', f: [1568, 1568], at: 0.54, dur: 1.2, a: 0.005, gain: 0.2 },
    { wave: 'saw', f: [261, 261], at: 0.54, dur: 1.4, a: 0.05, gain: 0.15, lp: 1200 },
  ] },
  coin: { len: 0.6, gain: 0.5, layers: [
    { wave: 'square', f: [988, 988], at: 0, dur: 0.08, a: 0.002, gain: 0.35, lp: 4000 },
    { wave: 'square', f: [1319, 1319], at: 0.08, dur: 0.4, a: 0.002, gain: 0.35, lp: 4000 },
  ] },
  ice_crack: { len: 1, gain: 0.6, layers: [
    { wave: 'noise', at: 0, dur: 0.05, a: 0.001, gain: 0.8, hp: 3000 },
    { wave: 'noise', at: 0.09, dur: 0.04, a: 0.001, gain: 0.6, hp: 3500 },
    { wave: 'sine', f: [3200, 2900], at: 0, dur: 0.6, a: 0.001, gain: 0.3 },
    { wave: 'sine', f: [4700, 4500], at: 0.05, dur: 0.4, a: 0.001, gain: 0.2 },
  ] },
  fire_whoosh: { len: 1.4, gain: 0.7, layers: [
    { wave: 'noise', at: 0, dur: 1.2, a: 0.15, gain: 0.7, bp: [600, 1.2], trem: [9, 0.4] },
    { wave: 'pink', at: 0, dur: 1.3, a: 0.2, gain: 0.4, lp: 900 },
  ] },
  wings_flap: { len: 1, gain: 0.6, layers: [
    { wave: 'noise', at: 0, dur: 0.18, a: 0.03, gain: 0.7, lp: 700 },
    { wave: 'noise', at: 0.33, dur: 0.18, a: 0.03, gain: 0.65, lp: 700 },
    { wave: 'noise', at: 0.66, dur: 0.18, a: 0.03, gain: 0.6, lp: 700 },
  ] },
  slime_squish: { len: 0.6, gain: 0.6, layers: [
    { wave: 'sine', f: [240, 90], at: 0, dur: 0.25, a: 0.005, gain: 0.7, vib: [20, 2] },
    { wave: 'noise', at: 0, dur: 0.2, a: 0.01, gain: 0.3, lp: 600 },
  ] },
  ghost_wail: { len: 3.5, gain: 0.55, echo: { time: 0.33, feedback: 0.55, mix: 0.5 }, layers: [
    { wave: 'sine', f: [520, 380], at: 0, dur: 3.2, a: 0.8, gain: 0.5, vib: [5, 1.5] },
    { wave: 'sine', f: [780, 570], at: 0.2, dur: 3.0, a: 0.9, gain: 0.2, vib: [4, 1.2] },
    { wave: 'noise', at: 0, dur: 3.2, a: 1, gain: 0.2, bp: [2000, 8], trem: [4, 0.6] },
  ] },
  bell_toll: { len: 5, gain: 0.7, echo: { time: 0.47, feedback: 0.5, mix: 0.45 }, layers: [
    { wave: 'sine', f: [196, 196], at: 0, dur: 4.6, a: 0.002, gain: 0.6 },
    { wave: 'sine', f: [392.5, 392.5], at: 0, dur: 3.5, a: 0.002, gain: 0.35 },
    { wave: 'sine', f: [466, 466], at: 0, dur: 2.4, a: 0.002, gain: 0.2 },
    { wave: 'sine', f: [587, 587], at: 0, dur: 1.8, a: 0.002, gain: 0.15 },
    { wave: 'noise', at: 0, dur: 0.04, a: 0.001, gain: 0.4, bp: [2500, 2] },
  ] },
});
export const SOUND_IDS = Object.freeze(Object.keys(SOUND_PRESETS));

const clamp = (v, a, b, d) => (Number.isFinite(+v) ? Math.max(a, Math.min(b, +v)) : d);

/** Обрезает рецепт по пределам (то же делает мод). */
export function cleanRecipe(r) {
  const len = clamp(r?.len, 0.05, SOUND_LIMITS.len, 1);
  const waves = ['sine', 'square', 'saw', 'tri', 'noise', 'pink'];
  const layers = (Array.isArray(r?.layers) ? r.layers : []).slice(0, SOUND_LIMITS.layers).map((l) => ({
    wave: waves.includes(l?.wave) ? l.wave : 'sine',
    f: [clamp(l?.f?.[0], 20, 8000, 440), clamp(l?.f?.[1] ?? l?.f?.[0], 20, 8000, 440)],
    at: clamp(l?.at, 0, len, 0), dur: clamp(l?.dur, 0.01, len, 0.3), a: clamp(l?.a, 0.001, 3, 0.01),
    gain: clamp(l?.gain, 0, 1, 0.5), curve: l?.curve === 'exp' ? 'exp' : 'lin',
    vib: l?.vib ? [clamp(l.vib[0], 0, 40, 0), clamp(l.vib[1], 0, 12, 0)] : null,
    trem: l?.trem ? [clamp(l.trem[0], 0, 60, 0), clamp(l.trem[1], 0, 1, 0)] : null,
    lp: l?.lp ? clamp(l.lp, 40, 12000, 0) : 0, hp: l?.hp ? clamp(l.hp, 20, 10000, 0) : 0,
    bp: l?.bp ? [clamp(l.bp[0], 40, 10000, 1000), clamp(l.bp[1], 0.3, 20, 2)] : null,
  }));
  const echo = r?.echo ? { time: clamp(r.echo.time, 0.02, 1, 0.2), feedback: clamp(r.echo.feedback, 0, 0.8, 0.3), mix: clamp(r.echo.mix, 0, 0.8, 0.3) } : null;
  return { len, gain: clamp(r?.gain, 0, 1, 0.7), drive: clamp(r?.drive, 0, 1, 0), echo, layers };
}

/** Детерминированный шум (одинаковый в лаунчере и в моде). */
function noiseGen(seed) {
  let s = seed >>> 0 || 22222;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >> 17; s ^= s << 5; s >>>= 0; return (s / 4294967296) * 2 - 1; };
}

/** Отсчёты моно Float32 [-1, 1]. pitch — множитель высоты (варианты ±10 %). */
export function synth(recipe, { rate = SOUND_LIMITS.rate, pitch = 1, seed = 7 } = {}) {
  const r = cleanRecipe(recipe);
  const n = Math.ceil(r.len * rate), out = new Float32Array(n);
  r.layers.forEach((L, li) => {
    const rnd = noiseGen(seed * 31 + li * 977);
    const start = Math.floor(L.at * rate), len = Math.min(n - start, Math.ceil(L.dur * rate));
    let phase = 0, lp = 0, hpPrev = 0, hpOut = 0;
    const pink = [0, 0, 0];
    // band-pass (RBJ) коэффициенты
    let bc = null;
    if (L.bp) {
      const w = (2 * Math.PI * L.bp[0]) / rate, al = Math.sin(w) / (2 * L.bp[1]), a0 = 1 + al;
      bc = { b0: al / a0, b2: -al / a0, a1: (-2 * Math.cos(w)) / a0, a2: (1 - al) / a0, x1: 0, x2: 0, y1: 0, y2: 0 };
    }
    const lpK = L.lp ? 1 - Math.exp((-2 * Math.PI * L.lp) / rate) : 1;
    const hpK = L.hp ? Math.exp((-2 * Math.PI * L.hp) / rate) : 0;
    for (let i = 0; i < len; i++) {
      const t = i / rate, p = i / Math.max(1, len);
      const fBase = L.curve === 'exp' ? L.f[0] * Math.pow(L.f[1] / L.f[0], p) : L.f[0] + (L.f[1] - L.f[0]) * p;
      const vib = L.vib ? Math.pow(2, (L.vib[1] * Math.sin(2 * Math.PI * L.vib[0] * t)) / 12) : 1;
      const f = fBase * vib * pitch;
      phase = (phase + f / rate) % 1;
      let v;
      switch (L.wave) {
        case 'square': v = phase < 0.5 ? 1 : -1; break;
        case 'saw': v = 2 * phase - 1; break;
        case 'tri': v = 1 - 4 * Math.abs(phase - 0.5); break;
        case 'noise': v = rnd(); break;
        case 'pink': { const w = rnd(); pink[0] = 0.997 * pink[0] + w * 0.029; pink[1] = 0.985 * pink[1] + w * 0.032; pink[2] = 0.95 * pink[2] + w * 0.048; v = (pink[0] + pink[1] + pink[2]) * 2.2; break; }
        default: v = Math.sin(2 * Math.PI * phase);
      }
      if (bc) { const y = bc.b0 * v + bc.b2 * bc.x2 - bc.a1 * bc.y1 - bc.a2 * bc.y2; bc.x2 = bc.x1; bc.x1 = v; bc.y2 = bc.y1; bc.y1 = y; v = y * 2.5; }
      if (L.lp) { lp += (v - lp) * lpK; v = lp; }
      if (L.hp) { hpOut = hpK * (hpOut + v - hpPrev); hpPrev = v; v = hpOut; }
      // огибающая: атака, затем экспоненциальное затухание до конца слоя
      const att = Math.min(1, t / L.a), rel = Math.pow(1 - p, 1.6);
      let env = att * rel;
      if (L.trem) env *= 1 - L.trem[1] * (0.5 + 0.5 * Math.sin(2 * Math.PI * L.trem[0] * t));
      out[start + i] += v * env * L.gain;
    }
  });
  if (r.drive > 0) { const k = 1 + r.drive * 8; for (let i = 0; i < n; i++) out[i] = Math.tanh(out[i] * k) / Math.tanh(k); }
  if (r.echo) {
    const d = Math.floor(r.echo.time * rate);
    for (let i = d; i < n; i++) out[i] += out[i - d] * r.echo.feedback * r.echo.mix * 2;
  }
  // нормализация к громкости рецепта
  let peak = 0;
  for (let i = 0; i < n; i++) peak = Math.max(peak, Math.abs(out[i]));
  const k = peak > 0 ? (0.92 * r.gain) / peak : 0;
  for (let i = 0; i < n; i++) out[i] *= k;
  // мягкие края: без щелчков
  const fade = Math.min(n, Math.floor(0.004 * rate));
  for (let i = 0; i < fade; i++) { out[i] *= i / fade; out[n - 1 - i] *= i / fade; }
  return out;
}
