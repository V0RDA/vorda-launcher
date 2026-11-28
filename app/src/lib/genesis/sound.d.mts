// Типы для sound.mjs (копия site/public/shared/genesis-sound.mjs).
export interface Layer { wave?: string; f?: [number, number]; at?: number; dur?: number; a?: number; gain?: number; curve?: string; vib?: [number, number] | null; trem?: [number, number] | null; lp?: number; hp?: number; bp?: [number, number] | null }
export interface Recipe { len?: number; gain?: number; drive?: number; echo?: { time: number; feedback: number; mix: number } | null; layers?: Layer[] }
export const SOUND_LIMITS: Readonly<{ len: number; layers: number; rate: number }>;
export const SOUND_PRESETS: Readonly<Record<string, Recipe>>;
export const SOUND_IDS: readonly string[];
export function cleanRecipe(r: Recipe): Required<Recipe>;
export function synth(r: Recipe, o?: { rate?: number; pitch?: number; seed?: number }): Float32Array;
