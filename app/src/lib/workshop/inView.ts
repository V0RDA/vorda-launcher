// Ленивые миниатюры Мастерской (27.11): тяжёлое (живая аура, отрисовка модели и позы в картинку) — только когда
// карточка подъехала к экрану. Один наблюдатель на все миниатюры, а не по одному на карточку.
type Cb = () => void;
let io: IntersectionObserver | null = null;
const waiting = new Map<Element, Cb>();

function observer(): IntersectionObserver | null {
  if (typeof IntersectionObserver === 'undefined') return null;
  io ??= new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        const cb = waiting.get(e.target);
        waiting.delete(e.target);
        io!.unobserve(e.target);
        cb?.();
      }
    },
    { rootMargin: '300px 0px' },
  );
  return io;
}

/** Svelte-действие: use:inView={() => (seen = true)} — один раз, когда элемент рядом с экраном. */
export function inView(el: Element, cb: Cb) {
  const o = observer();
  if (!o) {
    cb();
    return {};
  }
  waiting.set(el, cb);
  o.observe(el);
  return {
    update(next: Cb) {
      if (waiting.has(el)) waiting.set(el, next);
    },
    destroy() {
      waiting.delete(el);
      o.unobserve(el);
    },
  };
}
