// Миниатюры манекена одним общим WebGL2-контекстом (cosmetics-hd): маленькие неподвижные манекены (список образов
// Мастерской, витрины) не держат по своему контексту — браузер даёт их всего ~16, и каждый ест память. Один скрытый
// холст рисует миниатюру за миниатюрой и копирует кадр в 2D-холст карточки; перерисовка — только когда образ меняется.
// Очередь разбирается по нескольку штук за кадр, чтобы список из десятков образов не подвешивал интерфейс.
import { GlRenderer, type TexSlot } from './renderer';
import { Scene, newFrame, type LookInput } from './scene';
import { writeShadow } from './sprites';

export interface ThumbJob {
  /** ключ геометрии: одинаковый образ (без учёта скина) — одна сцена на все миниатюры */
  key: string;
  look: () => LookInput;
  /** текстуры: адреса картинок или готовые холсты (лицо Skin+, SVG-крылья) */
  tex: Partial<Record<TexSlot, string | HTMLCanvasElement | null | undefined>>;
  px: number;
  yaw: number;
  pitch: number;
  /** поза питомца Bedrock (look.ts petStill) и его подъём — неподвижный кадр как в примерке */
  petPose?: Float64Array | null;
  petLift?: number;
  /** размер холста в CSS-пикселях */
  w: number;
  h: number;
  target: HTMLCanvasElement;
}

let gl: GlRenderer | null = null;
let broken = false;
const scenes = new Map<string, Scene>();
const queue = new Map<HTMLCanvasElement, ThumbJob>();
let raf = 0;
const images = new Map<string, Promise<HTMLImageElement | null>>();
function image(url: string) {
  let p = images.get(url);
  if (!p) {
    p = new Promise((ok) => {
      const img = new Image();
      img.onload = () => ok(img);
      img.onerror = () => ok(null);
      img.src = url;
    });
    if (images.size > 96) images.clear();
    images.set(url, p);
  }
  return p;
}
/** Сколько миниатюр нарисовано общим контекстом (для замеров и тестов) */
export let drawn = 0;

// готовые картинки: тот же образ, скин, размер и поворот — копия без WebGL (рисуется один раз за запуск)
const done = new Map<string, HTMLCanvasElement>();
const sigOf = (j: ThumbJob) => [j.key, ...Object.entries(j.tex).map(([k, v]) => k + '=' + (typeof v === 'string' ? v : v ? 'canvas' : '')), j.px, j.yaw, j.pitch, j.w, j.h].join('|');
function blit(src: HTMLCanvasElement, t: HTMLCanvasElement) {
  if (t.width !== src.width || t.height !== src.height) (t.width = src.width), (t.height = src.height);
  const x = t.getContext('2d');
  if (!x) return;
  x.clearRect(0, 0, t.width, t.height);
  x.drawImage(src, 0, 0);
}

/** Поставить миниатюру в очередь (прежняя заявка того же холста заменяется); готовая — копируется сразу */
export function requestThumb(job: ThumbJob) {
  const hit = done.get(sigOf(job));
  if (hit) {
    queue.delete(job.target);
    return blit(hit, job.target);
  }
  queue.set(job.target, job);
  if (!raf && typeof requestAnimationFrame !== 'undefined') raf = requestAnimationFrame(pump);
}
export function cancelThumb(target: HTMLCanvasElement) {
  queue.delete(target);
}

async function texOf(src: string | HTMLCanvasElement | null | undefined): Promise<TexImageSource | null> {
  if (!src) return null;
  return typeof src === 'string' ? image(src) : src;
}
async function pump() {
  raf = 0;
  if (broken) return;
  if (!gl) {
    try {
      gl = new GlRenderer(document.createElement('canvas'));
    } catch {
      broken = true;
      return;
    }
  }
  // по 4 за кадр: десятки миниатюр не останавливают прокрутку
  const batch = [...queue.values()].slice(0, 4);
  for (const j of batch) {
    queue.delete(j.target);
    if (!j.target.isConnected) continue;
    const tex = await Promise.all((Object.keys(j.tex) as TexSlot[]).map(async (k) => [k, await texOf(j.tex[k])] as const));
    if (!gl || gl.lost) return;
    let s = scenes.get(j.key);
    if (!s) {
      s = new Scene(j.look());
      if (scenes.size > 24) scenes.delete(scenes.keys().next().value!);
      scenes.set(j.key, s);
    }
    gl.setScene(s);
    for (const [k, img] of tex) gl.setTexture(k, img);
    const f = newFrame();
    f.yaw = j.yaw;
    f.pitch = j.pitch;
    f.live = false;
    f.petPose = j.petPose ?? null;
    f.petLift = j.petLift ?? 0;
    const world = s.update(f);
    const { f: vf, u } = gl.fxBuffer(0);
    writeShadow(vf, u, 0, s.defs.length);
    const dpr = Math.min(1.5, window.devicePixelRatio || 1);
    gl.render(j.w, j.h, dpr, j.px, world, s.defs.length, 1, { normal: 0, add: 0, trail: 0, shadow: 0 });
    // кадр WebGL живёт до конца задачи — копируем сразу
    const t = j.target, W = Math.round(j.w * dpr), H = Math.round(j.h * dpr);
    if (t.width !== W || t.height !== H) (t.width = W), (t.height = H);
    const x = t.getContext('2d');
    if (x) {
      x.clearRect(0, 0, W, H);
      x.drawImage(gl.canvas as HTMLCanvasElement, 0, 0);
      drawn++;
      // запомнить картинку (до 96 штук): при возврате на экран — без перерисовки
      const keep = document.createElement('canvas');
      blit(t, keep);
      if (done.size >= 96) done.delete(done.keys().next().value!);
      done.set(sigOf(j), keep);
    }
  }
  if (queue.size && !raf) raf = requestAnimationFrame(pump);
}
