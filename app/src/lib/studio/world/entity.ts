// Сундуки и шалкеры в 3D-правке: у их модели блока нет формы (игра рисует их «сущностью»). Ядро отдаёт текстуру
// сущности 64×64 (studio_world/entity.rs → look.blocks[i].entity), а форму здесь строим по раскладке её UV, как в игре:
// корпус, крышка и замок; половинки двойного сундука (type=left|right); шалкер — низ и крышка, повёрнутые по facing.
// Координаты — «пиксели» блока 0..16, UV — в единицах плитки 0..16 (у текстуры 64×64 это пиксель / 4).
import type { Face, Part } from '$lib/museum/api';

type V3 = [number, number, number];
type Box = [number, number, number, number, number, number];
// Грани: 0 верх, 1 низ, 2 север, 3 юг, 4 восток, 5 запад.
const UP = 0,
  DOWN = 1,
  NORTH = 2,
  SOUTH = 3,
  EAST = 4,
  WEST = 5;

/** Развёртка коробки сущности (texOffs u,v; размеры w×h×d): верх, низ и четыре стороны — в пикселях текстуры. */
function unwrap(u: number, v: number, w: number, h: number, d: number) {
  const row = (a: number, b: number) => [a, v + d, b, v + d + h] as const;
  return { top: [u + d + w, v, u + d + 2 * w, v + d], bottom: [u + d, v, u + d + w, v + d], s0: row(u, u + d), s1: row(u + d, u + d + w), s2: row(u + d + w, u + 2 * d + w), s3: row(u + 2 * d + w, u + 2 * d + 2 * w) };
}
const px = (r: readonly number[]): [number, number, number, number] => [r[0] / 4, r[1] / 4, r[2] / 4, r[3] / 4];

/** Коробка с гранями. Лицо сундука — север (дальше поворачиваем по facing); cut — сколько пикселей снизу стороны видно. */
function part(b: Box, tex: number, uv: ReturnType<typeof unwrap>, cut = 0): Part {
  const f = (r: readonly number[]): Face => ({ tex, uv: px(r), tint: false });
  const side = (r: readonly number[]) => f(cut ? [r[0], r[3] - cut, r[2], r[3]] : r);
  const faces: (Face | null)[] = [];
  faces[UP] = f(uv.top);
  faces[DOWN] = f(uv.bottom);
  faces[NORTH] = side(uv.s3);
  faces[SOUTH] = side(uv.s1);
  faces[EAST] = side(uv.s0);
  faces[WEST] = side(uv.s2);
  return { from: [b[0], b[1], b[2]], to: [b[3], b[4], b[5]], faces };
}

/** Поворот по 90°: x — верх уходит на юг (грани вместе с коробкой), затем y — север уходит на восток. */
export function rotate(p: Part, x: number, y: number): Part {
  let { from, to } = p;
  let faces = p.faces.slice();
  for (let i = 0; i < (((x % 360) + 360) % 360) / 90; i++) {
    const a = [from[0], 16 - to[2], from[1]],
      b = [to[0], 16 - from[2], to[1]];
    from = [a[0], Math.min(a[1], b[1]), Math.min(a[2], b[2])] as V3;
    to = [b[0], Math.max(a[1], b[1]), Math.max(a[2], b[2])] as V3;
    const o = faces.slice();
    faces[SOUTH] = o[UP];
    faces[UP] = o[NORTH];
    faces[NORTH] = o[DOWN];
    faces[DOWN] = o[SOUTH];
  }
  for (let i = 0; i < (((y % 360) + 360) % 360) / 90; i++) {
    const a = [16 - to[2], from[1], from[0]],
      b = [16 - from[2], to[1], to[0]];
    from = [Math.min(a[0], b[0]), a[1], Math.min(a[2], b[2])] as V3;
    to = [Math.max(a[0], b[0]), b[1], Math.max(a[2], b[2])] as V3;
    const o = faces.slice();
    faces[EAST] = o[NORTH];
    faces[SOUTH] = o[EAST];
    faces[WEST] = o[SOUTH];
    faces[NORTH] = o[WEST];
  }
  faces = faces.map((f) => f ?? null);
  return { from, to, faces };
}

const YAW: Record<string, number> = { north: 0, east: 90, south: 180, west: 270 };
const prop = (state: string, k: string) => new RegExp(`[\\[,]${k}=(\\w+)`).exec(state)?.[1] ?? '';

/** Форма сундука или шалкера по текстуре сущности tex (номер в атласе); null — это не они. */
export function entityParts(state: string, tex: number): Part[] | null {
  const name = state.replace(/\[.*$/, '');
  if (/shulker_box$/.test(name)) {
    // низ виден на 4 пикселя под крышкой; крышка 12 — как закрытый шалкер в игре
    const parts = [part([0, 0, 0, 16, 4, 16], tex, unwrap(0, 28, 16, 8, 16), 4), part([0, 4, 0, 16, 16, 16], tex, unwrap(0, 0, 16, 12, 16))];
    const f = prop(state, 'facing') || 'up';
    const [rx, ry] = f === 'up' ? [0, 0] : f === 'down' ? [180, 0] : [270, YAW[f] ?? 0];
    return parts.map((p) => rotate(p, rx, ry));
  }
  if (!/chest$/.test(name)) return null;
  const type = prop(state, 'type');
  const yaw = YAW[prop(state, 'facing')] ?? 0;
  let parts: Part[];
  if (type === 'left' || type === 'right') {
    // половинка: левая (смотря на лицо) тянется к востоку, правая — к западу; замок — на стыке
    const [x0, x1, l0, l1] = type === 'left' ? [1, 16, 15, 16] : [0, 15, 0, 1];
    parts = [
      part([x0, 0, 1, x1, 9, 15], tex, unwrap(0, 19, 15, 10, 14), 9),
      part([x0, 9, 1, x1, 14, 15], tex, unwrap(0, 0, 15, 5, 14)),
      part([l0, 7, 0, l1, 11, 1], tex, unwrap(0, 0, 1, 4, 1)),
    ];
  } else {
    parts = [part([1, 0, 1, 15, 9, 15], tex, unwrap(0, 19, 14, 10, 14), 9), part([1, 9, 1, 15, 14, 15], tex, unwrap(0, 0, 14, 5, 14)), part([7, 7, 0, 9, 11, 1], tex, unwrap(0, 0, 2, 4, 1))];
  }
  return parts.map((p) => rotate(p, 0, yaw));
}
