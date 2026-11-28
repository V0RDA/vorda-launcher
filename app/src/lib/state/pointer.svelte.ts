// Положение курсора для параллакса сцены и взгляда персонажа (−1…1). Обновляется раз в кадр.
class Pointer {
  mx = $state(0);
  my = $state(0);
  x = 0;
  y = 0;
  #raf = 0;
  #nx = 0;
  #ny = 0;
  #on = false;

  start() {
    if (this.#on) return;
    this.#on = true;
    window.addEventListener('pointermove', this.#move, { passive: true });
  }
  stop() {
    this.#on = false;
    window.removeEventListener('pointermove', this.#move);
    cancelAnimationFrame(this.#raf);
    this.#raf = 0;
  }
  #move = (e: PointerEvent) => {
    this.x = e.clientX;
    this.y = e.clientY;
    this.#nx = (e.clientX / window.innerWidth) * 2 - 1;
    this.#ny = (e.clientY / window.innerHeight) * 2 - 1;
    if (!this.#raf)
      this.#raf = requestAnimationFrame(() => {
        this.#raf = 0;
        this.mx = Math.round(this.#nx * 100) / 100;
        this.my = Math.round(this.#ny * 100) / 100;
      });
  };
}

export const pointer = new Pointer();
