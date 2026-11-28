<script lang="ts" module>
  import { PALETTE, MONO_BY_DEFAULT, bands, shade } from './palette';
  import type { IconName } from './icons';

  // Градиенты светотени — один общий скрытый <svg> на документ, по паре на имя иконки
  // и только для тех, что реально показаны в цвете. Экземпляры лишь ссылаются на них.
  const SVG = 'http://www.w3.org/2000/svg';
  const made = new Map<IconName, Record<string, string>>();
  let host: SVGSVGElement | null = null;

  function grad(id: string, c: string) {
    const [hl, base, sh] = bands(c);
    const g = document.createElementNS(SVG, 'linearGradient');
    g.id = id;
    for (const [k, v] of [['x1', '0'], ['y1', '0'], ['x2', '1'], ['y2', '1']]) g.setAttribute(k, v);
    for (const [o, col] of [[0, hl], [0.34, hl], [0.34, base], [0.68, base], [0.68, sh], [1, sh]] as const) {
      const s = document.createElementNS(SVG, 'stop');
      s.setAttribute('offset', String(o));
      s.setAttribute('stop-color', col);
      g.appendChild(s);
    }
    return g;
  }

  /** CSS-переменные цветной иконки (создаёт её градиенты при первом показе). */
  function paint(name: IconName): Record<string, string> {
    const hit = made.get(name);
    if (hit) return hit;
    const [main, accent = shade(main, 0.45), outline = shade(main, 0.12)] = PALETTE[name] ?? ['#aab4c6'];
    const vars = { '--io': outline, '--im': main, '--ia': accent, '--igm': `url(#vi-${name}-m)`, '--iga': `url(#vi-${name}-a)` };
    if (typeof document !== 'undefined') {
      if (!host) {
        host = document.createElementNS(SVG, 'svg');
        host.setAttribute('aria-hidden', 'true');
        host.setAttribute('width', '0');
        host.setAttribute('height', '0');
        host.style.cssText = 'position:absolute;width:0;height:0;overflow:hidden';
        host.appendChild(document.createElementNS(SVG, 'defs'));
        document.body.appendChild(host);
      }
      host.firstChild!.appendChild(grad(`vi-${name}-m`, main));
      host.firstChild!.appendChild(grad(`vi-${name}-a`, accent));
    }
    made.set(name, vars);
    return vars;
  }
</script>

<script lang="ts">
  // Иконка из общего набора (icons.ts): «полупиксель» — квадратные концы, острые углы 90°/135°,
  // острее 45° срезаются (miterlimit 2), как ступенька пикселя.
  // tone: 'color' — своя палитра (по умолчанию для содержательных значков),
  //       'mono' — currentColor (по умолчанию для служебных: стрелки, крестик, галочка…).
  // Внутри .btn.primary, .btn.danger, .chip.on, .tag.ac и .ic-mono цветная иконка сама становится моно (base.css).
  import { ICONS } from './icons';

  let {
    name,
    size = 20,
    label,
    class: cls = '',
    tone,
  }: { name: IconName; size?: number; label?: string; class?: string; tone?: 'color' | 'mono' } = $props();

  const color = $derived((tone ?? (MONO_BY_DEFAULT.has(name) ? 'mono' : 'color')) === 'color');
  const v = $derived(color ? paint(name) : null);
</script>

<svg
  class="ic {cls}"
  class:vc={color}
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="square"
  stroke-linejoin="miter"
  stroke-miterlimit="2"
  role={label ? 'img' : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : 'true'}
  style:--io={v?.['--io']}
  style:--im={v?.['--im']}
  style:--ia={v?.['--ia']}
  style:--igm={v?.['--igm']}
  style:--iga={v?.['--iga']}
>
  {@html ICONS[name]}
</svg>

<style>
  .ic {
    flex: none;
    display: block;
  }
</style>
