// Типы для art.mjs (копия site/public/shared/genesis-art.mjs).
export interface IconOpts { shape?: string; kind?: string; color?: string; secondary?: string; liquid?: string; tier?: number; glow?: boolean }
export interface Pixels { size: number; rgba: Uint8ClampedArray; glow: Uint8Array; shape?: string }
export const TIER_RAMPS: readonly string[][];
export const TIER_NAMES: readonly string[];
export const SHAPE_IDS: readonly string[];
export const DEFAULT_SHAPE: Readonly<Record<string, string>>;
export const BLOCK_KINDS: readonly string[];
export function hexToRgb(hex: string): [number, number, number];
export function rgbToHex(rgb: number[]): string;
export function ramp(hex: string): string[];
export function silhouette(shape: string, tier?: number): readonly string[];
export function iconPalette(o?: IconOpts): Record<string, string>;
export function renderIcon(o?: IconOpts): Pixels;
export function hashSeed(text: string): number;
export function renderBlock(o?: { kind?: string; color?: string; accent?: string; seed?: number; side?: 'side' | 'top' }): Pixels;
export function exportSilhouettes(): Record<string, Record<number, readonly string[]>>;
