// Типы для model.mjs (копия site/public/shared/genesis-model.mjs).
export type Vec3 = [number, number, number];
export interface Cube { from: Vec3; size: Vec3; color: string; glow?: boolean; translucent?: boolean; inflate?: number }
export interface Bone { name: string; parent: string | null; pivot: Vec3; rot?: Vec3; cubes: Cube[] }
export interface Geometry { template: string; bones: Bone[]; height: number; width: number; floats: boolean }
export type Keys = [number, number, number, number][];
export interface Anim { len: number; loop: boolean; bones: Record<string, { rot?: Keys; pos?: Keys }> }
export interface CreatureSpec { template?: string; colors?: { primary?: string; secondary?: string; accent?: string; eyes?: string }; features?: string[]; boss?: boolean }
export const MODEL_LIMITS: Readonly<{ cubes: number; bones: number; size: number; keys: number; anims: number; len: number }>;
export const TEMPLATES: readonly string[];
export const FEATURES: readonly string[];
export const ANIM_NAMES: readonly string[];
export function buildCreature(spec?: CreatureSpec): { geometry: Geometry; animations: Record<string, Anim> };
export function poseAt(anim: Anim | undefined, t: number): Record<string, { rot: Vec3; pos: Vec3 }>;
export function cubeCount(g: Geometry | undefined): number;
