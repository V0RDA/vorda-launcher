<!-- Поле текста книги без кодов: выделил — нажал кнопку. Пишет `&`-коды или JSON-текст под версию сборки (text.ts).
     Набор, удаление, вставка и отмена — свои (rich.ts), браузер только рисует и двигает курсор: так оформление не плывёт.
     Подстановки `{…}` (картинка, ключ перевода, ссылка на сайт) — неделимые плашки. «Код» — правка как есть. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { untrack } from 'svelte';
  import { api } from './api';
  import { cmapOf, hasCyrillic } from './game/ttf';
  import { type Lines, type Pos, hasFlag, insert, lineLen, order, patch as patchLines, read, remove, samePos, textOf, typingStyle, wordEdge, write } from './rich';
  import { CODES, COLOR_RGB, COLOR_RU, type Patch, type Span, type Style, type StylePreset, contrast, rgbOf, styleAt, styleOf } from './text';
  import { VANILLA_FONTS, allStyles, dropOwnStyle, fontName, saveOwnStyle, useTextEnv } from './textenv.svelte';

  let {
    value,
    onchange,
    multiline = false,
    placeholder = '',
    disabled = false,
    links = false,
    label = 'Текст',
  }: {
    value: string[];
    onchange: (v: string[]) => void;
    multiline?: boolean;
    placeholder?: string;
    disabled?: boolean;
    /** можно ставить ссылки на квест или главу (описание) */
    links?: boolean;
    label?: string;
  } = $props();

  const envOf = useTextEnv();
  const env = $derived(envOf());

  let root = $state<HTMLDivElement>();
  let wrap = $state<HTMLDivElement>();
  let lines = $state.raw<Lines>([[]]);
  let src: string[] = [];
  let lastOut = '';
  let focused = $state(false);
  let menu = $state<'' | 'style' | 'color' | 'font' | 'link'>('');
  let code = $state(false);
  let sel = $state.raw<{ a: Pos; b: Pos }>({ a: { l: 0, c: 0 }, b: { l: 0, c: 0 } });
  /** стиль для набора с пустым выделением (нажали «Ж» без выделения) */
  let pending = $state.raw<Style | null>(null);
  let pendingAt: Pos | null = null;
  let hist: { lines: Lines; sel: { a: Pos; b: Pos } }[] = [];
  let redoStack: typeof hist = [];
  let lastGroup = '';
  let lastTime = 0;
  let hexIn = $state('');
  let linkQ = $state('');
  let ownName = $state('');
  let fontErr = $state('');
  let fontBusy = $state(false);
  let fontWarn = $state('');

  // ---------------------------------------------------------------------------------------------- значение снаружи

  $effect(() => {
    const v = value;
    const key = v.join('\n');
    if (key === lastOut) return;
    untrack(() => {
      lastOut = key;
      src = [...v];
      lines = read(multiline ? v : [v.join('')]);
      hist = [];
      redoStack = [];
      pending = null;
      if (root) paint();
    });
  });

  $effect(() => {
    if (root && !code) untrack(paint);
  });

  // ---------------------------------------------------------------------------------------------- рисование

  const cssColor = (c: string) => '#' + rgbOf(c).toString(16).padStart(6, '0');
  const linkName = (id: string) => env.links.find((x) => x.id === id)?.name ?? id;

  function chipLabel(raw: string): string {
    if (raw === '{@pagebreak}') return 'новая страница';
    if (raw.startsWith('{image:')) return 'картинка';
    if (raw.startsWith('{open_url:')) return 'ссылка на сайт';
    if (raw.startsWith('{') && raw.endsWith('}')) return `перевод: ${raw.slice(1, -1)}`;
    return 'JSON-текст';
  }

  // Текст квестов — из чужих сборок: только DOM-узлы и textContent, без innerHTML (правило R2, r2-content.test.ts).
  function spanEl(s: Span): HTMLSpanElement {
    const st = styleOf(s);
    const el = document.createElement('span');
    el.dataset.s = JSON.stringify(st);
    if (s.raw) {
      el.className = 'chip';
      el.contentEditable = 'false';
      el.dataset.raw = s.raw;
      el.title = s.raw;
      el.textContent = chipLabel(s.raw);
      return el;
    }
    const cls = [st.bold && 'b', st.italic && 'i', st.underline && 'u', st.strike && 's', st.obf && 'k', st.font && 'f', st.link && 'l'].filter(Boolean).join(' ');
    const tip = [st.font && `Шрифт: ${fontName(st.font)}`, st.link && `Ссылка: ${linkName(st.link)}`, st.obf && 'Шифр: в игре буквы мелькают'].filter(Boolean).join('\n');
    if (cls) el.className = cls;
    if (st.color) el.style.color = cssColor(st.color);
    if (tip) el.title = tip;
    el.textContent = s.text;
    return el;
  }

  function paint() {
    if (!root) return;
    root.replaceChildren(
      ...lines.map((l) => {
        const ln = document.createElement('div');
        ln.className = 'ln';
        if (l.length) ln.append(...l.map(spanEl));
        else ln.append(document.createElement('br'));
        return ln;
      }),
    );
  }

  // ---------------------------------------------------------------------------------------------- курсор ↔ позиция

  function lenOf(n: Node): number {
    let k = 0;
    for (const c of n.childNodes) {
      if (c.nodeType === 3) k += (c.textContent ?? '').length;
      else if (c instanceof HTMLElement) k += c.dataset.raw !== undefined ? c.dataset.raw.length : lenOf(c);
    }
    return k;
  }

  function posOf(node: Node, off: number): Pos | null {
    if (!root || !root.contains(node)) return null;
    if (node === root) {
      const n = lines.length - 1;
      return off >= root.childNodes.length ? { l: n, c: lineLen(lines[n]) } : { l: Math.min(off, n), c: 0 };
    }
    // внутри плашки — за ней
    const chip = (node instanceof Element ? node : node.parentElement)?.closest('[data-raw]');
    if (chip && root.contains(chip) && chip.parentNode) return posOf(chip.parentNode, [...chip.parentNode.childNodes].indexOf(chip as ChildNode) + 1);
    let el: Node | null = node;
    while (el && el.parentNode !== root) el = el.parentNode;
    if (!el) return null;
    const l = [...root.childNodes].indexOf(el as ChildNode);
    const r = document.createRange();
    r.setStart(el, 0);
    r.setEnd(node, off);
    return { l: Math.min(l, lines.length - 1), c: lenOf(r.cloneContents()) };
  }

  function locate(p: Pos): [Node, number] {
    const el = root!.childNodes[p.l] as HTMLElement | undefined;
    if (!el) return [root!, root!.childNodes.length];
    let left = p.c;
    const kids = [...el.childNodes];
    for (let i = 0; i < kids.length; i++) {
      const s = kids[i];
      if (!(s instanceof HTMLElement) || s.tagName === 'BR') continue;
      if (s.dataset.raw !== undefined) {
        if (left === 0) return [el, i];
        left -= s.dataset.raw.length;
        continue;
      }
      const len = (s.textContent ?? '').length;
      if (left <= len && s.firstChild) return [s.firstChild, left];
      left -= len;
    }
    return [el, kids.length && (kids[kids.length - 1] as HTMLElement).tagName === 'BR' ? 0 : kids.length];
  }

  function place(a: Pos, b: Pos = a) {
    if (!root) return;
    const s = getSelection();
    if (!s) return;
    const [an, ao] = locate(a);
    const [fn, fo] = locate(b);
    s.setBaseAndExtent(an, ao, fn, fo);
    sel = { a, b };
  }

  function readSel(): { a: Pos; b: Pos } | null {
    const s = getSelection();
    if (!s || !s.anchorNode || !s.focusNode) return null;
    const a = posOf(s.anchorNode, s.anchorOffset);
    const b = posOf(s.focusNode, s.focusOffset);
    return a && b ? { a, b } : null;
  }

  function onSelChange() {
    if (!focused || menu) return;
    const s = readSel();
    if (!s) return;
    sel = s;
    if (pending && pendingAt && !(samePos(s.a, pendingAt) && samePos(s.b, pendingAt))) pending = null;
  }

  $effect(() => {
    document.addEventListener('selectionchange', onSelChange);
    return () => document.removeEventListener('selectionchange', onSelChange);
  });

  // ---------------------------------------------------------------------------------------------- правка

  function emit() {
    const out = write(lines, src, env.caps);
    const v = multiline ? out : [out.join('')];
    lastOut = v.join('\n');
    onchange(v);
  }

  function commit(next: Lines, a: Pos, b: Pos = a, group = '') {
    const now = Date.now();
    if (!(group && group === lastGroup && now - lastTime < 1200)) {
      hist.push({ lines, sel });
      if (hist.length > 200) hist.shift();
    }
    lastGroup = group;
    lastTime = now;
    redoStack = [];
    lines = next;
    paint();
    place(a, b);
    emit();
  }

  function undo(back = true) {
    const from = back ? hist : redoStack;
    const to = back ? redoStack : hist;
    const h = from.pop();
    if (!h) return;
    to.push({ lines, sel });
    lines = h.lines;
    lastGroup = '';
    paint();
    place(h.sel.a, h.sel.b);
    emit();
  }

  /** Шаг влево/вправо: плашка — целиком, пара суррогатов — целиком */
  function step(sp: Span[], c: number, dir: -1 | 1): number {
    let pos = 0;
    for (const s of sp) {
      const s1 = pos + s.text.length;
      if (s.raw && (dir < 0 ? s1 === c : pos === c)) return dir < 0 ? pos : s1;
      pos = s1;
    }
    const t = sp.map((s) => s.text).join('');
    if (dir < 0) return c >= 2 && /[\uDC00-\uDFFF]/.test(t[c - 1]) && /[\uD800-\uDBFF]/.test(t[c - 2]) ? c - 2 : Math.max(0, c - 1);
    return /[\uD800-\uDBFF]/.test(t[c] ?? '') ? c + 2 : Math.min(t.length, c + 1);
  }

  function onBeforeInput(e: InputEvent) {
    if (disabled) return e.preventDefault();
    const t = e.inputType;
    if (t === 'insertCompositionText') return; // набор через IME — дочитаем на compositionend
    e.preventDefault();
    const s = readSel() ?? sel;
    const [a, b] = order(s.a, s.b);
    const collapsed = samePos(a, b);
    let cur = lines;
    let at = a;
    const cut = () => {
      if (!collapsed) ({ lines: cur, at } = remove(cur, a, b));
    };
    const put = (text: string, group = '') => {
      text = text.replace(/\r\n?/g, '\n');
      if (!multiline) text = text.replace(/\n+/g, ' ');
      if (!text && collapsed) return;
      const st = pending && pendingAt && samePos(pendingAt, a) ? { ...typingStyle(cur[a.l], a.c), ...pending } : undefined;
      cut();
      if (text) ({ lines: cur, at } = insert(cur, at, text, st && clean(st)));
      pending = null;
      commit(cur, at, at, group);
    };
    const del = (dir: -1 | 1, unit: 'char' | 'word' | 'line') => {
      if (!collapsed) {
        cut();
        return commit(cur, at, at);
      }
      const sp = cur[a.l];
      const len = lineLen(sp);
      let to: Pos;
      if (dir < 0) {
        if (a.c === 0) {
          if (a.l === 0) return;
          to = { l: a.l - 1, c: lineLen(cur[a.l - 1]) };
        } else to = { l: a.l, c: unit === 'char' ? step(sp, a.c, -1) : unit === 'word' ? wordEdge(sp, a.c, -1) : 0 };
      } else {
        if (a.c >= len) {
          if (a.l >= cur.length - 1) return;
          to = { l: a.l + 1, c: 0 };
        } else to = { l: a.l, c: unit === 'char' ? step(sp, a.c, 1) : unit === 'word' ? wordEdge(sp, a.c, 1) : len };
      }
      ({ lines: cur, at } = remove(cur, a, to));
      commit(cur, at, at, dir < 0 ? 'back' : 'fwd');
    };
    switch (t) {
      case 'insertText':
        return put(e.data ?? '', 'type');
      case 'insertReplacementText':
      case 'insertFromPaste':
      case 'insertFromPasteAsQuotation':
      case 'insertFromYank':
        return put(e.dataTransfer?.getData('text/plain') ?? e.data ?? '');
      case 'insertParagraph':
      case 'insertLineBreak':
        return multiline ? put('\n') : undefined;
      case 'deleteContentBackward':
        return del(-1, 'char');
      case 'deleteContentForward':
        return del(1, 'char');
      case 'deleteWordBackward':
        return del(-1, 'word');
      case 'deleteWordForward':
        return del(1, 'word');
      case 'deleteSoftLineBackward':
      case 'deleteHardLineBackward':
        return del(-1, 'line');
      case 'deleteSoftLineForward':
      case 'deleteHardLineForward':
        return del(1, 'line');
      case 'deleteByCut':
      case 'deleteContent':
        if (!collapsed) {
          cut();
          commit(cur, at, at);
        }
        return;
      case 'historyUndo':
        return undo(true);
      case 'historyRedo':
        return undo(false);
    }
  }

  /** IME: браузер вписал текст сам — перечитать строки из DOM */
  function onCompositionEnd() {
    if (!root) return;
    const s = readSel();
    const read1 = (n: Node): Span[] => {
      const out: Span[] = [];
      let last: Style = {};
      const walk = (x: Node, st: Style | null) => {
        if (x.nodeType === 3) {
          if (x.textContent) out.push({ ...(st ?? last), text: x.textContent });
          return;
        }
        if (!(x instanceof HTMLElement) || x.tagName === 'BR') return;
        if (x.dataset.raw !== undefined) {
          out.push({ ...(x.dataset.s ? JSON.parse(x.dataset.s) : {}), text: x.dataset.raw, raw: x.dataset.raw });
          return;
        }
        const my = x.dataset.s ? (JSON.parse(x.dataset.s) as Style) : st;
        if (my) last = my;
        x.childNodes.forEach((c) => walk(c, my));
      };
      walk(n, null);
      return out;
    };
    const next = [...root.childNodes].map(read1);
    commit(next.length ? next : [[]], s?.a ?? sel.a, s?.b ?? sel.b, 'type');
  }

  function onKey(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (e.key === 'Escape' && menu) {
      menu = '';
      e.preventDefault();
      return;
    }
    if (!mod || disabled) return;
    const k = e.code;
    if (k === 'KeyZ') {
      e.preventDefault();
      undo(!e.shiftKey);
    } else if (k === 'KeyY') {
      e.preventDefault();
      undo(false);
    } else if (k === 'KeyB' || k === 'KeyI' || k === 'KeyU') {
      e.preventDefault();
      toggle(k === 'KeyB' ? 'bold' : k === 'KeyI' ? 'italic' : 'underline');
    }
  }

  function onCopy(e: ClipboardEvent) {
    const s = readSel();
    if (!s || samePos(s.a, s.b) || !e.clipboardData) return;
    e.preventDefault();
    e.clipboardData.setData('text/plain', textOf(lines, s.a, s.b));
  }

  function onCut(e: ClipboardEvent) {
    const s = readSel();
    if (!s || samePos(s.a, s.b) || !e.clipboardData || disabled) return;
    e.preventDefault();
    e.clipboardData.setData('text/plain', textOf(lines, s.a, s.b));
    const r = remove(lines, s.a, s.b);
    commit(r.lines, r.at);
  }

  // ---------------------------------------------------------------------------------------------- кнопки

  const KEYS = ['color', 'bold', 'italic', 'underline', 'strike', 'obf', 'font'] as const;
  /** убрать то, что не умеет версия, и пустые флаги */
  function clean(st: Style): Style {
    const o = { ...st };
    if (!env.caps.fonts) delete o.font;
    if (!env.caps.links) delete o.link;
    for (const k of KEYS) if (!o[k]) delete o[k];
    return o;
  }

  /** Диапазон для кнопки: выделение, иначе слово под курсором (null — курсор между словами) */
  function range(): [Pos, Pos] | null {
    const [a, b] = order(sel.a, sel.b);
    if (!samePos(a, b)) return [a, b];
    const t = lines[a.l].map((s) => (s.raw ? '\u0000'.repeat(s.text.length) : s.text)).join('');
    const W = /[\p{L}\p{N}_-]/u;
    let s0 = a.c, s1 = a.c;
    while (s0 > 0 && W.test(t[s0 - 1])) s0--;
    while (s1 < t.length && W.test(t[s1])) s1++;
    return s0 < s1 ? [{ l: a.l, c: s0 }, { l: a.l, c: s1 }] : null;
  }

  function refocus() {
    root?.focus({ preventScroll: true });
  }

  function apply(pt: Patch) {
    if (disabled) return;
    const r = range();
    if (!r) {
      // между словами: стиль для того, что наберут
      const base = pending ?? {};
      const next: Style = { ...typingStyle(lines[sel.a.l], sel.a.c), ...base };
      if (pt === 'reset') pending = {};
      else Object.assign(next, pt), (pending = next);
      pendingAt = sel.a;
      refocus();
      place(sel.a);
      return;
    }
    const keep = samePos(sel.a, sel.b) ? [sel.a, sel.a] : [sel.a, sel.b];
    commit(patchLines(lines, r[0], r[1], pt), keep[0], keep[1]);
    refocus();
    place(keep[0], keep[1]);
  }

  function toggle(key: 'bold' | 'italic' | 'underline' | 'strike' | 'obf') {
    apply({ [key]: !on(key) });
  }

  function on(key: keyof Style): boolean {
    const r = range();
    if (!r) return !!(pending?.[key] ?? typingStyle(lines[sel.a.l] ?? [], sel.a.c)[key]);
    return hasFlag(lines, r[0], r[1], key);
  }

  const current = $derived.by(() => {
    void lines;
    const r = range();
    const p = r ? r[0] : sel.a;
    return pending && !r ? { ...typingStyle(lines[p.l] ?? [], p.c), ...pending } : r ? styleAt(lines[p.l] ?? [], p.c) : typingStyle(lines[p.l] ?? [], p.c);
  });
  const flags = $derived.by(() => {
    void lines, sel, pending;
    return { bold: on('bold'), italic: on('italic'), underline: on('underline'), strike: on('strike'), obf: on('obf') };
  });

  function preset(p: StylePreset) {
    apply({ color: p.style.color, bold: !!p.style.bold, italic: !!p.style.italic, underline: !!p.style.underline, strike: !!p.style.strike, obf: !!p.style.obf, font: env.caps.fonts ? p.style.font : undefined });
    menu = '';
  }
  function resetAll() {
    apply({ color: undefined, bold: false, italic: false, underline: false, strike: false, obf: false, font: undefined });
  }
  function color(c: string | undefined) {
    apply({ color: c });
    menu = '';
  }
  function setFont(f: string) {
    apply({ font: f || undefined });
    menu = '';
  }
  function setLink(id: string) {
    apply({ link: id || undefined });
    menu = '';
  }

  function open(m: typeof menu) {
    menu = menu === m ? '' : m;
    if (menu === 'color') hexIn = current.color?.startsWith('#') ? current.color : '';
    if (menu === 'link') linkQ = '';
    fontErr = '';
  }

  async function uploadFont() {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.ttf,.otf,font/ttf,font/otf';
    input.onchange = async () => {
      const f = input.files?.[0];
      if (!f) return;
      fontBusy = true;
      fontErr = '';
      try {
        const bytes = new Uint8Array(await f.arrayBuffer());
        const r = await api.iconPut(env.slug, f.name.replace(/\.(ttf|otf)$/i, ''), bytes, 'font');
        if (!r.font) throw new Error('Шрифт не принят.');
        env.onfont?.(r.font);
        setFont(r.font);
        if (!hasCyrillic(cmapOf(bytes))) fontWarn = 'В этом шрифте нет русских букв — в игре на их месте будут квадратики.';
      } catch (e) {
        fontErr = e instanceof Error ? e.message : String(e);
      } finally {
        fontBusy = false;
      }
    };
    input.click();
  }

  function saveOwn() {
    saveOwnStyle(ownName, current);
    ownName = '';
  }

  // ---------------------------------------------------------------------------------------------- списки, проверки

  const fontList = $derived.by(() => {
    const have = env.fonts;
    const vanilla = Object.keys(VANILLA_FONTS).filter((id) => !have || have.includes(id) || !have.some((x) => x.startsWith('minecraft:')));
    const pack = (have ?? []).filter((id) => !id.startsWith('minecraft:'));
    return { vanilla, pack };
  });

  const linkList = $derived.by(() => {
    const q = linkQ.trim().toLowerCase();
    return env.links.filter((x) => !q || x.name.toLowerCase().includes(q) || x.id.toLowerCase().includes(q)).slice(0, 80);
  });

  const warnings = $derived.by(() => {
    const out: string[] = [];
    const bad = new Set<string>();
    let obf = false;
    let lost = false;
    for (const sp of lines)
      for (const s of sp) {
        if (s.raw) continue;
        if (s.color && s.text.trim() && contrast(rgbOf(s.color), env.bg) < 3) bad.add(s.color);
        if (s.obf) obf = true;
        if ((s.font && !env.caps.fonts) || (s.link && !env.caps.links)) lost = true;
      }
    if (bad.size) out.push(`Плохо видно на тёмном окне книги: ${[...bad].map((c) => (c.startsWith('#') ? c : COLOR_RU[CODES.indexOf(c)].toLowerCase())).join(', ')}. Возьми цвет светлее.`);
    if (obf) out.push('Шифр: в игре эти буквы всё время мелькают, прочесть их нельзя.');
    if (fontWarn) out.push(fontWarn);
    if (lost) out.push('Шрифт и ссылки эта версия FTB Quests не понимает — при правке они снимутся.');
    return out;
  });

  const empty = $derived(lines.every((l) => !l.length));
  const show = $derived(!disabled && (focused || !!menu));

  function focusOut(e: FocusEvent) {
    if (wrap && e.relatedTarget instanceof Node && wrap.contains(e.relatedTarget)) return;
    focused = false;
    menu = '';
  }

  const swatch = (i: number) => '#' + COLOR_RGB[i].toString(16).padStart(6, '0');
  const sample = (st: Style) =>
    [st.color && `color:${cssColor(st.color)}`, st.bold && 'font-weight:700', st.italic && 'font-style:italic', [st.underline && 'underline', st.strike && 'line-through'].filter(Boolean).join(' ') && `text-decoration:${[st.underline && 'underline', st.strike && 'line-through'].filter(Boolean).join(' ')}`]
      .filter(Boolean)
      .join(';');
</script>

<div class="rtw" bind:this={wrap} onfocusin={() => (focused = true)} onfocusout={focusOut}>
  {#if code}
    <textarea
      class="input code mono"
      class:one={!multiline}
      {disabled}
      value={value.join('\n')}
      oninput={(e) => {
        const v = e.currentTarget.value;
        onchange(multiline ? v.split('\n') : [v.replace(/\n/g, ' ')]);
      }}
      aria-label="{label}: код"
    ></textarea>
  {:else}
    <div
      bind:this={root}
      class="input rt"
      class:multi={multiline}
      class:empty
      data-ph={placeholder}
      contenteditable={disabled ? 'false' : 'true'}
      role="textbox"
      tabindex="0"
      aria-multiline={multiline}
      aria-label={label}
      spellcheck="true"
      onbeforeinput={onBeforeInput}
      oncompositionend={onCompositionEnd}
      onkeydown={onKey}
      oncopy={onCopy}
      oncut={onCut}
      onmousedown={() => menu && (menu = '')}
      ondragstart={(e) => e.preventDefault()}
      ondrop={(e) => e.preventDefault()}
    ></div>
  {/if}

  {#if show}
    <div class="float">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="bar" onmousedown={(e) => e.target instanceof HTMLInputElement || e.preventDefault()}>
      {#if !code}
        <button class="tb wide" class:on={menu === 'style'} title="Готовые стили" onclick={() => open('style')}>Стиль</button>
        <button class="tb" class:on={menu === 'color'} title="Цвет" onclick={() => open('color')}>
          <span class="ca" style="border-color:{current.color ? cssColor(current.color) : 'var(--ink-3)'}">A</span>
        </button>
        <button class="tb" class:on={flags.bold} title="Жирный (Ctrl+B)" onclick={() => toggle('bold')}><b>Ж</b></button>
        <button class="tb" class:on={flags.italic} title="Курсив (Ctrl+I)" onclick={() => toggle('italic')}><i>К</i></button>
        <button class="tb" class:on={flags.underline} title="Подчёркнутый (Ctrl+U)" onclick={() => toggle('underline')}><u>П</u></button>
        <button class="tb" class:on={flags.strike} title="Зачёркнутый" onclick={() => toggle('strike')}><s>З</s></button>
        <button class="tb" class:on={flags.obf} title="Шифр (&k): буквы в игре мелькают" onclick={() => toggle('obf')}><span class="obf">?#</span></button>
        {#if env.caps.fonts}
          <button class="tb" class:on={menu === 'font' || !!current.font} title="Шрифт" onclick={() => open('font')}>Aa</button>
        {/if}
        {#if links && env.caps.links}
          <button class="tb" class:on={menu === 'link' || !!current.link} title="Ссылка на квест или главу" onclick={() => open('link')}><Icon name="link" size={13} /></button>
        {/if}
        <button class="tb" title="Убрать оформление" onclick={resetAll}><Icon name="undo" size={13} /></button>
      {/if}
      <span class="grow"></span>
      <button class="tb wide" class:on={code} title="Править как есть, с кодами" onclick={() => ((code = !code), (menu = ''))}>Код</button>
    </div>

    {#if menu}
      <div class="pop">
        {#if menu === 'style'}
          <div class="list">
            {#each allStyles(env) as p (p.id)}
              <div class="li">
                <button class="pick" onclick={() => preset(p)}><span style={sample(p.style)}>{p.name}</span></button>
                {#if p.own}<button class="x" title="Удалить свой стиль" onclick={() => dropOwnStyle(p.id)}><Icon name="x" size={11} /></button>{/if}
              </div>
            {/each}
          </div>
          <div class="own">
            <input class="input sm" placeholder="Сохранить стиль выделения как…" bind:value={ownName} onkeydown={(e) => e.key === 'Enter' && ownName.trim() && saveOwn()} />
            <button class="btn sm ghost fx" disabled={!ownName.trim()} onclick={saveOwn}>Сохранить</button>
          </div>
          <p class="hint">Без выделения стиль ложится на слово под курсором. Цвета всей книги — в «Цвета текста книги» у главы.</p>
        {:else if menu === 'color'}
          <div class="sw">
            {#each COLOR_RGB as _, i (i)}
              {@const weak = contrast(COLOR_RGB[i], env.bg) < 3}
              <button class="s" class:cur={current.color === CODES[i]} class:weak style="background:{swatch(i)}" title="{COLOR_RU[i]} (&{CODES[i]}){weak ? ' — плохо видно на тёмном окне' : ''}" onclick={() => color(CODES[i])}></button>
            {/each}
          </div>
          <div class="hexr">
            <button class="btn sm ghost fx" onclick={() => color(undefined)}>Без цвета</button>
            {#if env.caps.hex}
              <input type="color" value={hexIn || (current.color ? cssColor(current.color) : '#ffffff')} oninput={(e) => (hexIn = e.currentTarget.value.toUpperCase())} title="Свой цвет" />
              <input class="input sm mono" placeholder="#RRGGBB" bind:value={hexIn} onkeydown={(e) => e.key === 'Enter' && /^#[0-9a-f]{6}$/i.test(hexIn) && color(hexIn.toUpperCase())} />
              <button class="btn sm fx" disabled={!/^#[0-9a-f]{6}$/i.test(hexIn)} onclick={() => color(hexIn.toUpperCase())}>OK</button>
            {/if}
          </div>
          {#if !env.caps.hex}<p class="hint">Свои цвета (HEX) FTB Quests этой версии не понимает — только 16 цветов игры.</p>{/if}
        {:else if menu === 'font'}
          <div class="list">
            <button class="pick" class:cur={!current.font} onclick={() => setFont('')}>Обычный</button>
            {#each fontList.vanilla as f (f)}
              <button class="pick" class:cur={current.font === f} onclick={() => setFont(f)}>{fontName(f)} <span class="id">{f}</span></button>
            {/each}
            {#each fontList.pack as f (f)}
              <button class="pick" class:cur={current.font === f} onclick={() => setFont(f)}>{fontName(f)} <span class="id">из сборки</span></button>
            {/each}
          </div>
          <div class="own">
            <button class="btn sm ghost fx" disabled={fontBusy} onclick={uploadFont}><Icon name="upload" size={13} />{fontBusy ? 'Кладу…' : 'Свой шрифт TTF/OTF'}</button>
          </div>
          {#if fontErr}<p class="hint bad">{fontErr}</p>{/if}
          <p class="hint">Шрифт виден в «Как в игре». Текст со шрифтом Студия пишет JSON-строкой — FTB Quests её понимает.</p>
        {:else if menu === 'link'}
          <input class="input sm" placeholder="Найти квест или главу" bind:value={linkQ} />
          <div class="list">
            {#if current.link}<button class="pick" onclick={() => setLink('')}>Убрать ссылку</button>{/if}
            {#each linkList as x (x.kind + x.id)}
              <button class="pick" class:cur={current.link === x.id} onclick={() => setLink(x.id)}>
                <span class="kind">{x.kind === 'chapter' ? 'глава' : 'квест'}</span>{x.name}{#if x.where}<span class="id">{x.where}</span>{/if}
              </button>
            {:else}
              <p class="hint">Ничего не нашлось.</p>
            {/each}
          </div>
          <p class="hint">В игре слово станет щелчком: откроет квест или главу.</p>
        {/if}
      </div>
    {/if}
    </div>
  {/if}

  {#each warnings as w (w)}<p class="warn">{w}</p>{/each}
</div>

<style>
  .rtw {
    position: relative;
    display: grid;
    gap: 4px;
  }
  .rt {
    position: relative;
    min-height: 44px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    cursor: text;
    outline: none;
    line-height: 1.45;
    padding: 10px 14px;
    height: auto;
  }
  .rt.multi {
    min-height: 74px;
    max-height: 320px;
    overflow: auto;
    font-size: 13px;
  }
  .rt.empty::before {
    content: attr(data-ph);
    position: absolute;
    left: 15px;
    top: 10px;
    color: var(--ink-4);
    pointer-events: none;
  }
  .rt[contenteditable='false'] {
    opacity: 0.6;
    cursor: default;
  }
  .rt :global(.ln) {
    min-height: 1.45em;
  }
  .rt :global(.b) {
    font-weight: 700;
  }
  .rt :global(.i) {
    font-style: italic;
  }
  .rt :global(.u) {
    text-decoration: underline;
  }
  .rt :global(.s) {
    text-decoration: line-through;
  }
  .rt :global(.u.s) {
    text-decoration: underline line-through;
  }
  .rt :global(.k) {
    background: repeating-linear-gradient(135deg, rgba(255, 255, 255, 0.08) 0 3px, transparent 3px 6px);
    border-radius: 2px;
  }
  .rt :global(.f) {
    box-shadow: inset 0 -2px 0 rgba(160, 200, 255, 0.35);
  }
  .rt :global(.l) {
    text-decoration: underline dotted;
    text-underline-offset: 3px;
  }
  .rt :global(.chip) {
    display: inline-block;
    padding: 0 6px;
    margin: 0 1px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
    color: var(--ink-3);
    font-size: 11px;
    line-height: 1.6;
    user-select: none;
    vertical-align: 1px;
  }
  .code {
    height: auto;
    padding: 10px 14px;
    min-height: 74px;
    resize: vertical;
    font-size: 12px;
    line-height: 1.4;
  }
  .code.one {
    min-height: 44px;
    resize: none;
  }
  .float {
    position: absolute;
    top: calc(100% + 2px);
    left: 0;
    right: 0;
    z-index: 30;
    display: grid;
    gap: 4px;
  }
  .bar {
    /* глобальный .bar из design/base.css — полоска прогресса (height: 4px, overflow: hidden): сбрасываем,
       иначе панель «Стиль · Ж · К…» сплющивается до 8 px и её не видно */
    height: auto;
    overflow: visible;
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    padding: 3px;
    border-radius: 10px;
    background: #14151b;
    border: 1px solid var(--line);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
  }
  .tb {
    min-width: 26px;
    height: 26px;
    padding: 0 5px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-2);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
    display: grid;
    place-items: center;
  }
  .tb.wide {
    padding: 0 8px;
    font-size: 12px;
  }
  .tb:hover {
    background: rgba(255, 255, 255, 0.06);
  }
  .tb.on {
    background: rgba(255, 255, 255, 0.12);
    color: var(--ink-1);
  }
  .ca {
    font-weight: 700;
    border-bottom: 3px solid;
    line-height: 1;
    padding: 0 2px 1px;
  }
  .obf {
    font-size: 11px;
    letter-spacing: -1px;
  }
  .grow {
    flex: 1;
  }
  .pop {
    display: grid;
    gap: 8px;
    padding: 8px;
    border-radius: 12px;
    background: #14151b;
    border: 1px solid var(--line);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.5);
    max-height: 340px;
    overflow: auto;
  }
  .list {
    display: grid;
    gap: 1px;
    max-height: 220px;
    overflow: auto;
  }
  .li {
    display: flex;
    align-items: center;
  }
  .pick {
    flex: 1;
    text-align: left;
    border: 0;
    background: transparent;
    color: var(--ink-1);
    font: inherit;
    font-size: 13px;
    padding: 6px 8px;
    border-radius: 7px;
    cursor: pointer;
    display: flex;
    gap: 8px;
    align-items: baseline;
    min-width: 0;
  }
  .pick:hover,
  .pick.cur {
    background: rgba(255, 255, 255, 0.07);
  }
  .x {
    border: 0;
    background: transparent;
    color: var(--ink-3);
    cursor: pointer;
    padding: 4px;
  }
  .id,
  .kind {
    color: var(--ink-4);
    font-size: 11px;
  }
  .id {
    margin-left: auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .own,
  .hexr {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .own .input,
  .hexr .input {
    flex: 1;
    min-width: 0;
    height: 30px;
  }
  .hexr input[type='color'] {
    width: 30px;
    height: 30px;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
  }
  .sw {
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    gap: 4px;
  }
  .s {
    aspect-ratio: 1;
    border-radius: 6px;
    border: 1px solid rgba(255, 255, 255, 0.15);
    cursor: pointer;
    position: relative;
  }
  .s.cur {
    outline: 2px solid var(--ink-1);
    outline-offset: 1px;
  }
  .s.weak::after {
    content: '';
    position: absolute;
    inset: 3px;
    border-radius: 3px;
    background: repeating-linear-gradient(135deg, rgba(255, 255, 255, 0.35) 0 1px, transparent 1px 4px);
  }
  .hint {
    margin: 0;
    color: var(--ink-4);
    font-size: 11px;
    line-height: 1.4;
  }
  .hint.bad,
  .warn {
    color: #f0b35a;
  }
  .warn {
    margin: 0;
    font-size: 11px;
    line-height: 1.4;
  }
</style>
