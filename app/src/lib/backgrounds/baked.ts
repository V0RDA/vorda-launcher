// Запечённые кадры кинематографичных сцен: считаются заранее (vox3d, у разработчиков) и лежат в
// app/public/backgrounds/baked/<id>-1920.webp, <id>.webp (2560×1440), <id>-3840.webp и <id>-thumb.webp (480×270). У игрока ничего не считается.
// Перепечь: превью vorda-catalog → bake (см. docs/handoff/backgrounds.md).

/** Сцены, для которых есть готовый кадр. */
export const BAKED = new Set(['sunset-sea', 'aurora', 'nether', 'meadow', 'cherry', 'taiga', 'sky', 'village', 'camp', 'night', 'end', 'neon']);
/** Поднять при перепекании — браузер не возьмёт старый кадр из кэша */
const V = 1;

export const bakedUrl = (id: string) => `/backgrounds/baked/${id}.webp?v=${V}`;
/** Три размера: браузер берёт по экрану и масштабу Windows (1080p → 1920, 1440p → 2560, 4K и 150 % → 3840). */
export const bakedSrcset = (id: string) => `/backgrounds/baked/${id}-1920.webp?v=${V} 1920w, /backgrounds/baked/${id}.webp?v=${V} 2560w, /backgrounds/baked/${id}-3840.webp?v=${V} 3840w`;
export const bakedThumb = (id: string) => `/backgrounds/baked/${id}-thumb.webp?v=${V}`;

export type Weather = 'none' | 'snow' | 'petals' | 'embers' | 'motes' | 'rain' | 'fireflies' | 'portal';

/** Погода поверх кадра (лёгкий слой частиц) — под стать сцене. */
const WEATHER: Record<string, { kind: Weather; color: string }> = {
  aurora: { kind: 'snow', color: 'rgb(217,230,255)' },
  nether: { kind: 'embers', color: 'rgb(255,140,51)' },
  meadow: { kind: 'motes', color: 'rgb(255,230,140)' },
  cherry: { kind: 'petals', color: 'rgb(255,184,219)' },
  taiga: { kind: 'snow', color: 'rgb(255,255,255)' },
  camp: { kind: 'fireflies', color: 'rgb(217,255,115)' },
  end: { kind: 'portal', color: 'rgb(204,128,255)' },
  neon: { kind: 'rain', color: 'rgb(153,179,255)' },
};
export function weatherOf(id: string): { kind: Weather; color: string } {
  return WEATHER[id] ?? { kind: 'none', color: 'rgb(255,255,255)' };
}
