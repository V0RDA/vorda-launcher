// Один цикл кадров на всё приложение (cosmetics-hd): каждый WebGL2-манекен — подписчик, а не свой
// requestAnimationFrame. Цикл стоит, когда окно скрыто, лаунчер спит или ни один подписчик не жив (вне экрана,
// миниатюра без анимации) — и сам просыпается, когда это меняется (kick).
type Job = { live(): boolean; frame(now: number, dt: number): void };

const jobs = new Set<Job>();
let raf = 0, last = 0, paused: () => boolean = () => false;

/** Внешнее условие паузы (сон лаунчера) — задаёт приложение */
export function setPause(fn: () => boolean) {
  paused = fn;
}
function loop(now: number) {
  raf = 0;
  if (typeof document !== 'undefined' && document.hidden) return;
  if (paused()) return;
  const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
  last = now;
  let any = false;
  for (const j of jobs) {
    if (!j.live()) continue;
    any = true;
    j.frame(now, dt);
  }
  if (any) raf = requestAnimationFrame(loop);
  else last = 0;
}
/** Разбудить цикл (подписчик ожил, окно показали, лаунчер проснулся) */
export function kick() {
  if (!raf && typeof requestAnimationFrame !== 'undefined') {
    last = 0;
    raf = requestAnimationFrame(loop);
  }
}
export function subscribe(j: Job): () => void {
  jobs.add(j);
  kick();
  return () => jobs.delete(j);
}
if (typeof document !== 'undefined') document.addEventListener('visibilitychange', () => !document.hidden && kick());
