<script lang="ts">
  // Портал запуска (волна 3): разлом открывается под персонажем — свечение, затягивающиеся частицы,
  // кольца искажения. Живёт только на время анимации (≈2,6 с), рисует один canvas; DPR ≤ 1,5.
  // reduced — короткая версия без частиц: вспышка кольца 0,4 с (только если игрок сам выбрал «Меньше движения» в лаунчере).
  // calm (28.11) — «спокойнее»: системное «уменьшение движения» или слабый ПК. Портал раскрывается мягче, без столба
  // света и вспышки, частиц втрое меньше и они медленнее — но персонаж в него проваливается (владелец: «спокойнее, а не выключено»).
  import { onMount } from 'svelte';

  let { width = 420, reduced = false, calm = false, ondone }: { width?: number; reduced?: boolean; calm?: boolean; ondone?: () => void } = $props();

  const H_RATIO = 0.62;
  let canvas: HTMLCanvasElement;

  onMount(() => {
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      ondone?.();
      return;
    }
    const dpr = Math.min(1.5, devicePixelRatio || 1);
    const W = width;
    const H = Math.round(width * H_RATIO);
    canvas.width = W * dpr;
    canvas.height = H * dpr;
    ctx.scale(dpr, dpr);

    const css = getComputedStyle(document.documentElement);
    const ac = css.getPropertyValue('--ac').trim() || '#5bc6fa';
    const cx = W / 2;
    const cy = H * 0.72; // плоскость портала — под ступнями
    const RX = W * 0.36;
    const RY = RX * 0.3;
    const total = reduced ? 450 : 2600;

    // Частицы стекаются по спирали к центру разлома
    type P = { a: number; r: number; s: number; z: number; hue: number };
    const ps: P[] = reduced ? [] : Array.from({ length: calm ? 44 : 140 }, () => ({ a: Math.random() * Math.PI * 2, r: 0.6 + Math.random() * 0.9, s: 0.6 + Math.random() * 1.2, z: Math.random() * 1.6, hue: Math.random() }));

    const ease = (t: number) => 1 - Math.pow(1 - Math.min(1, Math.max(0, t)), 3);
    let raf = 0;
    const t0 = performance.now();

    function frame(now: number) {
      const t = (now - t0) / total;
      ctx!.clearRect(0, 0, W, H);
      if (t >= 1) {
        ondone?.();
        return;
      }
      // раскрытие 0–0,22; держится; схлопывание 0,86–1
      const open = reduced ? Math.sin(t * Math.PI) : calm ? (t < 0.84 ? ease(t / 0.32) : 1 - ease((t - 0.84) / 0.16)) : t < 0.86 ? ease(t / 0.22) : 1 - ease((t - 0.86) / 0.14);
      const rx = RX * open;
      const ry = RY * open;
      const pulse = calm ? 1 : 1 + Math.sin(now / 90) * 0.03;
      const slow = calm ? 0.5 : 1;

      ctx!.save();
      ctx!.globalCompositeOperation = 'lighter';

      // столб света вверх
      if (!reduced && !calm) {
        const g = ctx!.createLinearGradient(0, cy, 0, cy - H * 0.9);
        g.addColorStop(0, withAlpha(ac, 0.5 * open));
        g.addColorStop(1, withAlpha(ac, 0));
        ctx!.fillStyle = g;
        ctx!.beginPath();
        ctx!.moveTo(cx - rx * 0.8, cy);
        ctx!.lineTo(cx - rx * 0.35, cy - H);
        ctx!.lineTo(cx + rx * 0.35, cy - H);
        ctx!.lineTo(cx + rx * 0.8, cy);
        ctx!.fill();
      }

      // внешнее свечение
      const glow = ctx!.createRadialGradient(cx, cy, 0, cx, cy, rx * 1.7 + 1);
      glow.addColorStop(0, withAlpha(ac, 0.8 * open));
      glow.addColorStop(1, withAlpha(ac, 0));
      ctx!.fillStyle = glow;
      ctx!.beginPath();
      ctx!.ellipse(cx, cy, rx * 1.7 + 1, ry * 2.4 + 1, 0, 0, Math.PI * 2);
      ctx!.fill();
      ctx!.restore();

      // тёмная глубина разлома
      if (rx > 1) {
        const void_ = ctx!.createRadialGradient(cx, cy + ry * 0.2, 0, cx, cy, rx);
        void_.addColorStop(0, 'rgba(2,3,8,0.98)');
        void_.addColorStop(0.75, 'rgba(6,8,20,0.92)');
        void_.addColorStop(1, withAlpha(ac, 0.5));
        ctx!.fillStyle = void_;
        ctx!.beginPath();
        ctx!.ellipse(cx, cy, rx * pulse, ry * pulse, 0, 0, Math.PI * 2);
        ctx!.fill();

        // кольца искажения: бегут от кромки к центру
        ctx!.save();
        ctx!.globalCompositeOperation = 'lighter';
        for (let k = 0; k < 3; k++) {
          const ph = ((now / (calm ? 1400 : 700) + k / 3) % 1) as number;
          const kr = 1 - ph;
          ctx!.strokeStyle = withAlpha(ac, 0.5 * ph * open);
          ctx!.lineWidth = 1.5;
          ctx!.beginPath();
          ctx!.ellipse(cx, cy, rx * kr, ry * kr, 0, 0, Math.PI * 2);
          ctx!.stroke();
        }
        // кромка
        ctx!.strokeStyle = withAlpha('#ffffff', 0.85 * open);
        ctx!.lineWidth = 3;
        ctx!.shadowColor = ac;
        ctx!.shadowBlur = 28;
        ctx!.beginPath();
        ctx!.ellipse(cx, cy, rx * pulse, ry * pulse, 0, 0, Math.PI * 2);
        ctx!.stroke();
        ctx!.shadowBlur = 0;

        // частицы
        for (const p of ps) {
          p.a += 0.035 * p.s * slow;
          p.r -= 0.006 * p.s * slow;
          p.z -= 0.012 * p.s * slow;
          if (p.r < 0.05) {
            p.r = 0.9 + Math.random() * 0.6;
            p.z = 0.4 + Math.random() * 1.2;
          }
          const x = cx + Math.cos(p.a) * rx * p.r;
          const y = cy + Math.sin(p.a) * ry * p.r - Math.max(0, p.z) * 40 * open;
          const a = Math.min(1, p.r) * open;
          ctx!.fillStyle = p.hue > 0.7 ? withAlpha('#ffffff', a) : withAlpha(ac, a);
          const sz = 1.6 + p.s * 1.8;
          ctx!.fillRect(x - sz / 2, y - sz / 2, sz, sz);
        }
        ctx!.restore();
      }

      // вспышка в момент, когда персонаж скрылся
      const flash = reduced || calm ? 0 : Math.max(0, 1 - Math.abs(t - 0.8) / 0.06);
      if (flash > 0) {
        ctx!.save();
        ctx!.globalCompositeOperation = 'lighter';
        const fg = ctx!.createRadialGradient(cx, cy, 0, cx, cy, RX * 1.2);
        fg.addColorStop(0, withAlpha('#ffffff', 0.8 * flash));
        fg.addColorStop(1, withAlpha(ac, 0));
        ctx!.fillStyle = fg;
        ctx!.fillRect(0, 0, W, H);
        ctx!.restore();
      }
      raf = requestAnimationFrame(frame);
    }
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  });

  /** #rrggbb / rgb(...) + прозрачность */
  function withAlpha(c: string, a: number): string {
    const al = Math.max(0, Math.min(1, a)).toFixed(3);
    if (c.startsWith('#')) {
      const h = c.length === 4 ? c.slice(1).split('').map((x) => x + x).join('') : c.slice(1, 7);
      const n = parseInt(h, 16);
      return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${al})`;
    }
    const m = c.match(/\d+(\.\d+)?/g);
    return m ? `rgba(${m[0]},${m[1]},${m[2]},${al})` : `rgba(91,198,250,${al})`;
  }
</script>

<canvas bind:this={canvas} class="portal" style:width="{width}px" style:height="{Math.round(width * H_RATIO)}px" style:margin-left="{-width / 2}px" aria-hidden="true"></canvas>

<style>
  .portal {
    position: absolute;
    left: 50%;
    pointer-events: none;
  }
</style>
