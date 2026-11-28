<script lang="ts">
  // Эффекты предмета танца поверх манекена (сессия cosmetics-fx): светящийся след взмаха клинка (лента между
  // рукоятью и остриём за последние доли секунды), частицы с предмета (искры, лепестки, ноты, угли) и вспышка
  // призыва. Точки берутся с меток PropPart (data-pa/pb/pe/pq/pg) — где предмет на экране сейчас, со всеми
  // поворотами манекена и клипа. 2D-холст вне .mq-fig: не добавляет 3D-слоёв. Частиц не больше 160.
  import { loadAtlas, tint } from './Aura.svelte';
  import { SOFT } from './auraFx';
  import type { PropFx } from './props';

  let { root, fx, px }: { root: HTMLElement; fx: PropFx; px: number } = $props();
  let canvas: HTMLCanvasElement;

  type Pt = [number, number];
  interface Part { x: number; y: number; vx: number; vy: number; age: number; life: number; size: number; color: number; cell: number; add: boolean; ang: number; spin: number; a: number; flat: boolean }
  const hex = (c: number, a: number) => `rgba(${(c >> 16) & 255},${(c >> 8) & 255},${c & 255},${a})`;

  $effect(() => {
    const host = root, FX = fx, u = px;
    if (!host || !canvas) return;
    const M = 24 * u; // поле вокруг манекена: след и искры выходят за его рамку
    const ctx = canvas.getContext('2d')!;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const trails = new Map<string, { a: Pt; b: Pt; t: number }[]>();
    const owed = new Map<string, number>();
    const parts: Part[] = [];
    let raf = 0, last = 0, t = 0, burst = false, gone = false;
    const TL = 0.2 * (FX.trail?.w ?? 1); // длина следа, с

    const center = (el: Element, rr: DOMRect): Pt => {
      const r = el.getBoundingClientRect();
      return [r.left + r.width / 2 - rr.left + M, r.top + r.height / 2 - rr.top + M];
    };
    const spawn = (at: Pt, e: { cell: number; c: number[]; life: number; sz: [number, number]; add?: number; up: number; spread: number; spin?: number; a?: number; flat?: number }) => {
      if (parts.length >= 160) return;
      parts.push({
        x: at[0], y: at[1],
        vx: (Math.random() - 0.5) * e.spread * u * 2, vy: -e.up * u + (Math.random() - 0.5) * e.spread * u,
        age: 0, life: e.life * (0.75 + Math.random() * 0.5), size: (e.sz[0] + Math.random() * (e.sz[1] - e.sz[0])) * u,
        color: e.c[Math.floor(Math.random() * e.c.length)], cell: e.cell, add: !!e.add, ang: Math.random() * Math.PI * 2,
        spin: (e.spin ?? 0) * (Math.random() < 0.5 ? -1 : 1), a: e.a ?? 1, flat: !!e.flat,
      });
    };

    const frame = (now: number) => {
      if (gone) return;
      const dt = last ? Math.min(0.05, (now - last) / 1000) : 0;
      last = now;
      t += dt;
      const rr = host.getBoundingClientRect();
      const W = Math.round(rr.width + M * 2), H = Math.round(rr.height + M * 2);
      if (canvas.width !== Math.round(W * dpr) || canvas.height !== Math.round(H * dpr)) {
        canvas.width = Math.round(W * dpr);
        canvas.height = Math.round(H * dpr);
        canvas.style.width = W + 'px';
        canvas.style.height = H + 'px';
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, W, H);
      ctx.globalCompositeOperation = 'lighter';

      // вспышка призыва: кольцо и звёзды от кисти
      if (!burst && FX.summon) {
        const g = host.querySelector('[data-pg]');
        if (g) {
          burst = true;
          const at = center(g, rr);
          for (let i = 0; i < 16; i++) spawn(at, { cell: 3, c: [FX.summon.c, 0xffffff], life: 0.6, sz: [1.2, 2.2], add: 1, up: 0, spread: 22 });
          spawn(at, { cell: 18, c: [FX.summon.c], life: 0.45, sz: [10, 12], add: 1, up: 0, spread: 0 });
        }
      }

      // след взмаха: лента между рукоятью и остриём за последние TL секунд
      if (FX.trail) {
        const bs = host.querySelectorAll('[data-pb]');
        for (const el of host.querySelectorAll('[data-pa]')) {
          const k = (el as HTMLElement).dataset.pa!;
          const bEl = [...bs].find((x) => (x as HTMLElement).dataset.pb === k);
          if (!bEl) continue;
          const h = trails.get(k) ?? [];
          h.push({ a: center(el, rr), b: center(bEl, rr), t });
          while (h.length && t - h[0].t > TL) h.shift();
          trails.set(k, h);
          const [c0, c1] = [FX.trail.c[0], FX.trail.c[1] ?? FX.trail.c[0]];
          for (let i = 1; i < h.length; i++) {
            const p = h[i - 1], q = h[i];
            const f = 1 - (t - q.t) / TL;
            if (f <= 0) continue;
            const mid = (s: Pt, e: Pt, k2: number): Pt => [s[0] + (e[0] - s[0]) * k2, s[1] + (e[1] - s[1]) * k2];
            // широкая мягкая часть и яркая полоса у острия
            ctx.fillStyle = hex(c0, 0.18 * f * f);
            ctx.beginPath();
            ctx.moveTo(...mid(p.a, p.b, 0.25)); ctx.lineTo(...p.b); ctx.lineTo(...q.b); ctx.lineTo(...mid(q.a, q.b, 0.25));
            ctx.fill();
            ctx.fillStyle = hex(c1, 0.5 * f * f);
            ctx.beginPath();
            ctx.moveTo(...mid(p.a, p.b, 0.75)); ctx.lineTo(...p.b); ctx.lineTo(...q.b); ctx.lineTo(...mid(q.a, q.b, 0.75));
            ctx.fill();
          }
          if (h.length > 1) {
            ctx.strokeStyle = hex(0xffffff, 0.6);
            ctx.lineWidth = Math.max(1, u * 0.35);
            ctx.beginPath();
            h.forEach((s, i) => (i ? ctx.lineTo(...s.b) : ctx.moveTo(...s.b)));
            ctx.stroke();
          }
        }
      }

      // частицы с меток предмета
      (FX.emit ?? []).forEach((e, ei) => {
        for (const el of host.querySelectorAll(`[data-pe$=":${ei}"]`)) {
          const key = (el as HTMLElement).dataset.pe!;
          const n = (owed.get(key) ?? Math.random()) + e.rate * dt;
          let k = n;
          if (k >= 1) {
            const p = center(el, rr);
            const qEl = host.querySelector(`[data-pq="${key}"]`);
            const q = qEl ? center(qEl, rr) : p;
            while (k >= 1) {
              const r = Math.random();
              spawn([p[0] + (q[0] - p[0]) * r, p[1] + (q[1] - p[1]) * r], e);
              k -= 1;
            }
          }
          owed.set(key, k);
        }
      });
      for (let i = parts.length - 1; i >= 0; i--) {
        const p = parts[i];
        p.age += dt;
        if (p.age >= p.life) { parts.splice(i, 1); continue; }
        p.x += p.vx * dt; p.y += p.vy * dt; p.vx *= 0.96; p.vy *= 0.96; p.ang += p.spin * dt;
        const k = p.age / p.life;
        const img = tint(p.cell, p.color);
        if (!img) continue;
        ctx.globalCompositeOperation = p.add ? 'lighter' : 'source-over';
        ctx.globalAlpha = p.a * Math.min(1, k * 6) * (1 - k) ** 0.7;
        ctx.imageSmoothingEnabled = SOFT.has(p.cell);
        const s = p.size * (p.cell === 18 ? 0.3 + k : 1);
        ctx.save();
        ctx.translate(p.x, p.y);
        if (p.flat) ctx.scale(1, 0.3);
        if (p.ang) ctx.rotate(p.ang);
        ctx.drawImage(img, -s / 2, -s / 2, s, s);
        ctx.restore();
      }
      ctx.globalAlpha = 1;
      raf = requestAnimationFrame(frame);
    };
    void loadAtlas().then(() => { if (!gone) raf = requestAnimationFrame(frame); });
    return () => {
      gone = true;
      cancelAnimationFrame(raf);
    };
  });
</script>

<canvas bind:this={canvas} class="prop-fx" style:left="{-24 * px}px" style:top="{-24 * px}px" aria-hidden="true"></canvas>

<style>
  .prop-fx {
    position: absolute;
    pointer-events: none;
    z-index: 3;
  }
</style>
