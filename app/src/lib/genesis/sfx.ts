// Звуки Genesis в лаунчере: рецепт → отсчёты (sound.mjs, тот же синтез, что в моде) → AudioBuffer.
// Свой AudioContext (создаётся по жесту игрока), громкость — из настроек звуков интерфейса.
import { synth, SOUND_PRESETS, type Recipe } from './sound.mjs';
import { audio } from '../sound/audio';

let ac: AudioContext | null = null;
const buffers = new Map<string, AudioBuffer>();
let current: AudioBufferSourceNode | null = null;
let loop: { src: AudioBufferSourceNode; gain: GainNode } | null = null;

function ctx(): AudioContext | null {
  if (!ac) {
    try {
      ac = new AudioContext({ latencyHint: 'interactive' });
    } catch {
      return null;
    }
  }
  if (ac.state === 'suspended') void ac.resume();
  return ac;
}

function buffer(key: string, recipe: Recipe, pitch = 1): AudioBuffer | null {
  const c = ctx();
  if (!c) return null;
  const k = key + ':' + pitch.toFixed(2);
  const hit = buffers.get(k);
  if (hit) return hit;
  const data = synth(recipe, { rate: 22050, pitch });
  const b = c.createBuffer(1, data.length, 22050);
  b.copyToChannel(new Float32Array(data), 0);
  buffers.set(k, b);
  return b;
}

/** Сыграть звук по имени пресета или рецепту. force — даже если звуки интерфейса выключены (кнопка «Слушать»). */
export function playSound(id: string, recipe?: Recipe, { force = false, pitch = 1, volume = 1 } = {}): number {
  if (!force && (!audio.sfxOn || audio.sfxVol <= 0)) return 0;
  const r = recipe ?? SOUND_PRESETS[id];
  if (!r) return 0;
  const c = ctx(), b = buffer(id, r, pitch);
  if (!c || !b) return 0;
  current?.stop();
  const src = c.createBufferSource(), g = c.createGain();
  g.gain.value = Math.max(0.05, audio.sfxVol || 0.6) * volume;
  src.buffer = b;
  src.connect(g).connect(c.destination);
  src.start();
  current = src;
  src.onended = () => { if (current === src) current = null; };
  return b.duration;
}

/** Фон (гул хоррора): тихо по кругу, пока открыт раздел. */
export function ambient(id: string | null, volume = 0.25) {
  if (loop) {
    const l = loop;
    loop = null;
    try {
      l.gain.gain.setTargetAtTime(0.0001, ac!.currentTime, 0.4);
      setTimeout(() => l.src.stop(), 1500);
    } catch { /* уже остановлен */ }
  }
  if (!id || !audio.sfxOn) return;
  const c = ctx(), r = SOUND_PRESETS[id], b = r && buffer(id, r);
  if (!c || !b) return;
  const src = c.createBufferSource(), g = c.createGain();
  src.buffer = b;
  src.loop = true;
  g.gain.value = 0.0001;
  g.gain.setTargetAtTime(volume * (audio.sfxVol || 0.6), c.currentTime, 1.2);
  src.connect(g).connect(c.destination);
  src.start();
  loop = { src, gain: g };
}

export function stopSounds() {
  current?.stop();
  current = null;
  ambient(null);
}
