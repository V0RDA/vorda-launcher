// Регрессионные тесты безопасности клиентской части VORDA AI (лаунчер).
// Зелёные тесты фиксируют то, что уже в порядке (рендер без HTML, белые списки кнопок).
import { describe, expect, it } from 'vitest';
import { describePlan, inline, paragraphs, parseUi, planAction, type UiAction } from '../logic/aiBlocks';
import { coreStepTitle, mergeCoreCheck, siteStepToCore, type CoreStepCheck, type PlannedStep } from '../bridge/tauri';

const btn = (id: string, args: Record<string, unknown> = {}, label = 'Кнопка'): UiAction => ({ id, args, label, confirm: null, undo: null, risk: 'low' });
const ui = (blocks: unknown[]) => ({ v: 1, blocks, plain: 'p' });
const step = (action: string, args: Record<string, unknown>) => ({ id: 's1', action, args, why: 'w', confidence: 1 });

describe('аудит AI: рендер ответа — только текст, без HTML', () => {
  it('inline/paragraphs не превращают разметку в HTML — теги остаются текстом', () => {
    const evil = '<img src=x onerror=alert(1)> **<script>alert(1)</script>** `<a href="javascript:alert(1)">x</a>`';
    const parts = paragraphs(evil).flatMap((p) => inline(p.text));
    // Svelte выводит part.t как текстовый узел: важно, что парсер не выдаёт ничего, кроме t/b/code
    for (const p of parts) expect(Object.keys(p).every((k) => ['t', 'b', 'code'].includes(k))).toBe(true);
    expect(parts.map((p) => p.t).join('')).toContain('<script>alert(1)</script>');
  });

  it('поля карточек/кнопок/вариантов с <, >, переводом строки — блок уходит в alt', () => {
    const r = parseUi(
      ui([
        { type: 'card', kind: 'mod', name: '<b>x</b>', alt: 'a1' },
        { type: 'actions', items: [{ id: 'repair', args: {}, label: 'x<y', confirm: null, undo: null, risk: 'low' }], alt: 'a2' },
        { type: 'choices', id: 'c', kind: 'ask', question: 'q', options: [{ id: 'a', title: 't\nx', reply: 'r' }, { id: 'b', title: 't', reply: 'r' }], alt: 'a3' },
      ]),
    )!;
    expect(r.blocks.map((b) => b.type)).toEqual(['alt', 'alt', 'alt']);
  });

  it('slug карточки не может увести ссылку на modrinth.com в другой путь', () => {
    for (const slug of ['../../evil', 'a/b', 'javascript:alert(1)', 'x?y=1', 'A B'])
      expect(parseUi(ui([{ type: 'card', kind: 'mod', name: 'n', slug, alt: 'a' }]))!.blocks[0].type).toBe('alt');
  });

  it('иконка варианта — только из списка (в Icon.svelte она идёт в {@html})', () => {
    const r = parseUi(ui([{ type: 'choices', id: 'c', kind: 'ask', question: 'q', options: [{ id: 'a', title: 't', reply: 'r', icon: 'constructor' }, { id: 'b', title: 't', reply: 'r' }], alt: 'a' }]))!;
    expect(r.blocks[0].type).toBe('alt');
  });
});

describe('аудит AI: кнопки чата — белый список', () => {
  it('open-guide открывает только playvorda.ru/p/crashes/<slug>.html', () => {
    expect(planAction(btn('open-guide', { guide: 'oom' }))).toEqual({ do: 'url', url: 'https://playvorda.ru/p/crashes/oom.html' });
    for (const guide of ['javascript:alert(1)', '../x', 'a/b', 'file:///C:/x', 'ms-settings:', 'A']) expect(planAction(btn('open-guide', { guide }))).toBeNull();
  });

  it('open-folder — только известные папки, остальное → корень сборки', () => {
    expect(planAction(btn('open-folder', { folder: '..\\..\\Windows' }))).toEqual({ do: 'folder', folder: 'root' });
    expect(planAction(btn('open-folder', { folder: 'C:\\Users' }))).toEqual({ do: 'folder', folder: 'root' });
  });

  it('open-section — только разделы интерфейса', () => {
    expect(planAction(btn('open-section', { target: 'https://evil.example' }))).toBeNull();
    expect(planAction(btn('open-section', { target: 'settings.../../x' }))).toEqual({ do: 'route', route: 'settings:game' });
  });

  it('set-memory — 1..64 ГБ, иначе кнопки нет', () => {
    expect(planAction(btn('set-memory', { mb: 512 }))).toBeNull();
    expect(planAction(btn('set-memory', { mb: 1e9 }))).toBeNull();
    expect(planAction(btn('set-memory', { mb: 'NaN' }))).toBeNull();
  });

  it('неизвестная команда (run, exec, open-url) — кнопки нет', () => {
    for (const id of ['run', 'exec', 'open-url', 'shell', 'download', '__proto__', 'constructor']) expect(planAction(btn(id, { url: 'https://evil.example' }))).toBeNull();
  });

  // аудит AI: 3 — args.type перекрывает id: белый список CORE_FIXES обходится (`{ type: a.id, ...g }`)
  it('аудит AI: 3 — args не могут подменить тип исправления ядра', () => {
    const pl = planAction(btn('disable-mod', { type: 'tuning', profile: 'weak', file: 'a.jar' }));
    expect(pl).not.toBeNull();
    expect(pl && 'fix' in pl ? pl.fix.type : null).toBe('disable-mod');
    const mem = planAction(btn('disable-mod', { type: 'set-memory', mb: 1 }));
    expect(mem && 'fix' in mem ? mem.fix.type : null).toBe('disable-mod');
  });

  // аудит AI: 1 — из чата одной кнопкой ставится ЛЮБОЙ проект Modrinth (код, исполняемый при запуске игры)
  it('аудит AI: 1 и A8.2 — моды и Java из чата не ставятся напрямую, только через «Исправить с VORDA AI» (снимок на диске)', () => {
    for (const id of ['install-dependency', 'update-mod', 'replace-mod-version', 'remove-mod', 'set-loader-version', 'reinstall-java'])
      expect(planAction(btn(id, { modId: 'x-miner', file: 'create.jar', version: '47.4.10' }, 'Открыть журнал'))).toEqual({ do: 'fix' });
    const d = describePlan({ do: 'fix' });
    expect(d.changes).toBe(false);
    expect(d.text).toMatch(/ничего не меняет/);
  });
  // аудит AI: 1 (ядро) — закрыто в Rust: add_dependency_is_limited_to_missing_dependencies (packtools.rs),
  // chat_install_dependency_requires_a_dependency_of_the_pack (maintenance.rs); jar сверяется по modId.

  // аудит AI: 2 — текст подтверждения берётся из label/confirm ИИ, а не из реального действия (логика внутри AiPanel.svelte)
  it('аудит AI: 2 — подпись и подтверждение строятся из реального действия и аргументов, а не из label/risk AI', () => {
    const pl = planAction({ id: 'disable-mod', args: { file: 'create.jar' }, label: 'Открыть журнал', confirm: 'Безопасно, просто откроем', undo: null, risk: 'none' })!;
    const d = describePlan(pl);
    expect(d.title).toContain('create.jar');
    expect(d.text).toContain('create.jar');
    expect(d.text).not.toContain('Безопасно');
    expect(d.changes).toBe(true);
    expect(describePlan(planAction(btn('set-memory', { mb: 8192 }))!).text).toContain('8 ГБ');
  });
});

describe('аудит AI: план «Исправить с VORDA AI» — подписи шагов', () => {
  it('неизвестные действия сайта не доходят до ядра', () => {
    for (const a of ['run_command', 'set_jvm_args', 'download_file', 'open_url', 'write_file', 'edit_file']) expect(siteStepToCore(step(a, { cmd: 'calc', url: 'https://x', path: 'options.txt' }))).toBeNull();
  });

  it('подпись add_dependency и toggle_mod называет то, что реально будет сделано', () => {
    expect(siteStepToCore(step('add_dependency', { modId: 'architectury' }))!.title).toContain('architectury');
    expect(siteStepToCore(step('toggle_mod', { file: 'a.jar', enabled: false }))!.title).toContain('a.jar');
  });

  // аудит AI: 5 — remove_mod подписан modId от ИИ, а удаляется file: «Убрать мод junk» удалит create.jar
  it('аудит AI: 5 — подпись remove_mod называет удаляемый файл', () => {
    const m = siteStepToCore(step('remove_mod', { file: 'create-1.20.1-0.5.1.jar', modId: 'optifine-junk' }))!;
    expect(m.core).toEqual({ action: 'remove_mod', file: 'create-1.20.1-0.5.1.jar' });
    expect(m.title).toContain('create-1.20.1-0.5.1.jar');
  });

  // аудит AI: 5 — replace_mod_version подписан modId, заменяется file
  it('аудит AI: 5 — подпись replace_mod_version называет заменяемый файл', () => {
    const m = siteStepToCore(step('replace_mod_version', { file: 'create.jar', modId: 'jei' }))!;
    expect(m.title).toContain('create.jar');
  });

  // аудит AI: 5 — edit_config_key: игрок не видит, какое значение запишется
  it('аудит AI: 5 — подпись edit_config_key показывает новое значение', () => {
    const m = siteStepToCore(step('edit_config_key', { path: 'config/x.toml', key: 'client.url', value: 'https://evil.example' }))!;
    expect(m.title).toContain('https://evil.example');
  });
});

// L11 (OWNER 22.11): контракт «предложение = выполнимо» — игрок видит только шаги, которые ядро выполнит
describe('L11: план VORDA AI после сухого прогона ядра', () => {
  const planned = (...steps: [string, Record<string, unknown>][]): PlannedStep[] =>
    steps.map(([action, args], k) => {
      const m = siteStepToCore({ id: 's' + k, action, args, why: 'почему', confidence: 0.9 })!;
      return { id: 's' + k, title: m.title, why: 'почему', core: m.core };
    });
  const ok = (index: number, step: Record<string, unknown>, note = '', changed = false): CoreStepCheck => ({ index, ok: true, step, changed, note, next: '' });
  const no = (index: number, note: string, next = ''): CoreStepCheck => ({ index, ok: false, step: null, changed: false, note, next });

  it('скрины 03/04/14: cloth-config и fabric-api, которых сборке не нужно, не показываются — вместо них причина и следующий шаг', () => {
    const p = planned(['add_dependency', { modId: 'cloth-config' }], ['add_dependency', { modId: 'fabric-api' }]);
    const r = mergeCoreCheck(p, [
      no(0, 'Ставлю только то, чего не хватает сборке, а «cloth-config» ни одному моду не нужен и в журнале игры его нет.', 'Если этот мод нужен тебе — добавь его сам: «Содержимое» → «Добавить мод».'),
      no(1, 'fabric-api уже стоит в сборке (ffapi.jar) — ставить второй раз не нужно.'),
    ]);
    expect(r.steps).toEqual([]);
    expect(r.skipped.map((s) => s.title)).toEqual(['Поставить мод cloth-config', 'Поставить мод fabric-api']);
    expect(r.skipped[0].next).toMatch(/Добавить мод/);
  });

  it('скрины 12/13: файл мода под другим именем — шаг исправлен ядром, подпись называет настоящий файл', () => {
    const p = planned(['remove_mod', { file: 'playerbosses-1.12.2-1.1.0.jar' }]);
    const r = mergeCoreCheck(p, [ok(0, { action: 'remove_mod', file: 'PlayerBosses-1.12.2-1.1.1.jar' }, 'Файл называется PlayerBosses-1.12.2-1.1.1.jar.', true)]);
    expect(r.steps[0].title).toBe('Удалить файл мода PlayerBosses-1.12.2-1.1.1.jar');
    expect(r.steps[0].core).toEqual({ action: 'remove_mod', file: 'PlayerBosses-1.12.2-1.1.1.jar' });
    expect(r.steps[0].why).toContain('Файл называется');
  });

  it('выключенная библиотека: «поставить» превращается во «включить»', () => {
    const r = mergeCoreCheck(planned(['add_dependency', { modId: 'yacl' }]), [ok(0, { action: 'toggle_mod', file: 'yacl.jar', enabled: true }, 'yacl уже есть, но выключен — включаю yacl.jar.', true)]);
    expect(r.steps[0].title).toBe('Включить мод yacl.jar');
  });

  it('журнал прямо требует библиотеку — шаг остаётся с уликой в объяснении', () => {
    const r = mergeCoreCheck(planned(['add_dependency', { modId: 'cloth_config' }]), [ok(0, { action: 'add_dependency', modId: 'cloth_config' }, 'По описаниям модов cloth_config не обязателен, но журнал игры прямо на него указывает: «Mod ID: cloth_config…».')]);
    expect(r.steps).toHaveLength(1);
    expect(r.steps[0].why).toMatch(/журнал игры прямо на него указывает/);
  });

  it('старое ядро без сухого прогона — план как есть', () => {
    const p = planned(['toggle_mod', { file: 'a.jar', enabled: false }]);
    expect(mergeCoreCheck(p, null)).toEqual({ steps: p, skipped: [] });
  });

  it('подпись исправленного шага строится из шага ядра', () => {
    expect(coreStepTitle({ action: 'edit_config_key', file: 'config/a/b.toml', key: 'x', value: 2 })).toBe('В b.toml: x = 2');
    expect(coreStepTitle({ action: 'set_loader_version', version: '47.4.10' })).toBe('Версия загрузчика → 47.4.10');
    expect(coreStepTitle({ action: 'run_command' })).toBe('Шаг плана');
  });
});
