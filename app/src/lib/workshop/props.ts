// Предметы в танцах (микрофон, катана, мечи, гитара…): данные из /nexus/props.json — их делает
// mod/art/props/build.cjs из моделей Blockbench (.geo.json), те же, что рисует мод (NexusPropLayer).
// Пространство — модель Minecraft: пиксели, y вниз, −z вперёд; кисть у y = 10.

export type PropAt = 'R' | 'L' | 'B' | 'H' | 'T';
/** [x0, y0, z0, x1, y1, z1, цвет, pivot x, y, z, поворот x, y, z (градусы), группа (0 — неподвижна)] */
export type PropCube = number[];
/** Живая деталь: опора, вращение °/с по x, y, z, покачивание [dx, dy, dz, Гц], пульс [доля, Гц] */
export interface PropGroup {
  p: [number, number, number];
  spin?: [number, number, number];
  bob?: [number, number, number, number];
  pulse?: [number, number];
}
/** Частицы с точки p (или отрезка p–q) предмета: клетка атласа аур, частота в секунду, жизнь, подъём и разброс, px/с */
export interface PropEmit {
  p: [number, number, number];
  q?: [number, number, number];
  cell: number;
  c: number[];
  rate: number;
  life: number;
  sz: [number, number];
  add?: number;
  up: number;
  spread: number;
  spin?: number;
  a?: number;
  flat?: number;
}
export interface PropFx {
  /** след взмаха между точками a и b (рукоять и остриё) */
  trail?: { a: [number, number, number]; b: [number, number, number]; c: number[]; w?: number };
  emit?: PropEmit[];
  /** призыв: вспышка цвета c, обороты turns вокруг оси */
  summon?: { c: number; turns: number; axis: 'x' | 'y' | 'z' };
}
export interface PropModel {
  at: PropAt;
  c: PropCube[];
  g?: PropGroup[];
  fx?: PropFx;
}
export interface PropsFile {
  version: number;
  pal: [number, number, number, number][];
  props: Record<string, PropModel>;
  moves: Record<string, { p: string; s?: [number, number] }>;
}

let file: PropsFile | null = null;
let loading: Promise<PropsFile | null> | null = null;
/** Загрузить один раз (лениво — только когда включили движение) */
export function loadProps(): Promise<PropsFile | null> {
  loading ??= fetch('/nexus/props.json')
    .then((r) => (r.ok ? (r.json() as Promise<PropsFile>) : null))
    .then((f) => (file = f))
    .catch(() => null);
  return loading;
}
export const propsFile = () => file;

/** Предмет движения и окно, когда он в руке (секунды клипа); null — движение без предмета */
export function propFor(f: PropsFile | null, move: string | null | undefined): { model: PropModel; show: [number, number] | null } | null {
  if (!f || !move) return null;
  const m = f.moves[move];
  const model = m ? f.props[m.p] : undefined;
  return model ? { model, show: m.s ?? null } : null;
}

/** Масштаб предмета во времени клипа t: появляется и исчезает за 0,12 с (smoothstep), вне окна — 0 */
export function propScale(show: [number, number] | null, t: number): number {
  if (!show) return 1;
  const k = 0.12;
  const s = (x: number) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));
  return Math.min(s((t - show[0]) / k), s((show[1] - t) / k));
}

/** Цвет палитры с освещением грани (как у вокселей Мастерской); светящиеся — без тени */
export function faceColor(f: PropsFile, ci: number, light: number): string {
  const [r, g, b, kind] = f.pal[ci] ?? [200, 200, 200, 0];
  // энергия — полупрозрачная, складывается со светом за ней (mix-blend-mode в PropPart)
  if (kind === 2) return `rgba(${r},${g},${b},0.42)`;
  const glow = kind === 1;
  const k = glow ? 1 + Math.max(0, light) * 0.5 : 1 + light;
  const ch = (v: number) => Math.max(0, Math.min(255, Math.round(light > 0 && !glow ? v + (255 - v) * light * 0.6 : v * k)));
  return `rgb(${ch(r)},${ch(g)},${ch(b)})`;
}

/** Призыв предмета: за 0,55 с — вырастает с перелётом (1,12) и делает turns оборотов; в out — [масштаб, угол °] (кадр без аллокаций) */
export function summonInto(turns: number, age: number, out: [number, number] | number[]): [number, number] {
  const k = Math.max(0, Math.min(1, age / 0.55));
  const e = 1 - Math.pow(1 - k, 3);
  const c1 = 1.70158, c3 = c1 + 1;
  const back = k >= 1 ? 1 : 1 + c3 * Math.pow(k - 1, 3) + c1 * Math.pow(k - 1, 2);
  out[0] = Math.max(0, back);
  out[1] = turns * 360 * (1 - e);
  return out as [number, number];
}
/** То же с новым массивом (CSS-манекен, тесты) */
export const summonAt = (turns: number, age: number): [number, number] => summonInto(turns, age, [0, 0]);
/** Энергия палитры (вид 2) — для смешения граней */
export const isEnergy = (f: PropsFile, ci: number) => (f.pal[ci]?.[3] ?? 0) === 2;
