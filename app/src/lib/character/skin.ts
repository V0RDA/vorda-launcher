// UV-развёртка скина Minecraft 64×64 для CSS 3D кубоидов.

export interface Cuboid {
  /** левый верхний угол развёртки в текселях */
  u: number;
  v: number;
  /** ширина, высота, глубина в текселях */
  w: number;
  h: number;
  d: number;
}

export type FaceName = 'front' | 'back' | 'right' | 'left' | 'top' | 'bottom';

export interface Face {
  name: FaceName;
  /** смещение текстуры (тексели) */
  tu: number;
  tv: number;
  /** размер грани (тексели) */
  fw: number;
  fh: number;
}

/** Стандартная развёртка кубоида Minecraft. */
export function faces(c: Cuboid): Face[] {
  const { u, v, w, h, d } = c;
  return [
    { name: 'top', tu: u + d, tv: v, fw: w, fh: d },
    { name: 'bottom', tu: u + d + w, tv: v, fw: w, fh: d },
    { name: 'right', tu: u, tv: v + d, fw: d, fh: h },
    { name: 'front', tu: u + d, tv: v + d, fw: w, fh: h },
    { name: 'left', tu: u + d + w, tv: v + d, fw: d, fh: h },
    { name: 'back', tu: u + d + w + d, tv: v + d, fw: w, fh: h },
  ];
}

/** CSS-трансформ грани внутри кубоида (px — размер текселя). */
export function faceTransform(f: FaceName, c: Cuboid, px: number): string {
  const W = c.w * px;
  const H = c.h * px;
  const D = c.d * px;
  switch (f) {
    case 'front':
      return `translateZ(${D / 2}px)`;
    case 'back':
      return `rotateY(180deg) translateZ(${D / 2}px)`;
    case 'right':
      return `rotateY(-90deg) translateZ(${W / 2}px)`;
    case 'left':
      return `rotateY(90deg) translateZ(${W / 2}px)`;
    case 'top':
      return `rotateX(90deg) translateZ(${H / 2}px)`;
    case 'bottom':
      return `rotateX(-90deg) translateZ(${H / 2}px)`;
  }
}

export const PARTS = {
  head: { base: { u: 0, v: 0, w: 8, h: 8, d: 8 }, over: { u: 32, v: 0, w: 8, h: 8, d: 8 } },
  body: { base: { u: 16, v: 16, w: 8, h: 12, d: 4 }, over: { u: 16, v: 32, w: 8, h: 12, d: 4 } },
  armR: { base: { u: 40, v: 16, w: 4, h: 12, d: 4 }, over: { u: 40, v: 32, w: 4, h: 12, d: 4 } },
  armL: { base: { u: 32, v: 48, w: 4, h: 12, d: 4 }, over: { u: 48, v: 48, w: 4, h: 12, d: 4 } },
  legR: { base: { u: 0, v: 16, w: 4, h: 12, d: 4 }, over: { u: 0, v: 32, w: 4, h: 12, d: 4 } },
  legL: { base: { u: 16, v: 48, w: 4, h: 12, d: 4 }, over: { u: 0, v: 48, w: 4, h: 12, d: 4 } },
} as const satisfies Record<string, { base: Cuboid; over: Cuboid }>;

/** Плащ 64×32: 10×16×1 */
export const CAPE: Cuboid = { u: 0, v: 0, w: 10, h: 16, d: 1 };

/** Ограничение поворота головы за курсором (ТЗ §6: ±45°). */
export function headYaw(mx: number): number {
  return Math.max(-45, Math.min(45, mx * 45));
}
export function headPitch(my: number): number {
  return Math.max(-20, Math.min(20, my * 20));
}
