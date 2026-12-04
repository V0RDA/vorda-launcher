import { describe, expect, it } from 'vitest';
import examplesJson from '../../../../ai/blocks-examples.json';
import { describePlan, inline, paragraphs, parseUi, planAction, sectionRoute, typedChars, validateUi, AI_ICONS } from './aiBlocks';
import { ICONS } from '../icons/icons';

// Общие примеры с сайтом (ai/blocks-examples.json): valid — рисуем блоками, invalid — текстом
const examples = examplesJson as unknown as {
  valid: { name: string; ui: unknown }[];
  invalid: { why: string; ui: unknown }[];
};

describe('VORDA AI: схема ui v1 — общие примеры с сайтом', () => {
  for (const ex of examples.valid)
    it(`годный: ${ex.name}`, () => {
      expect(validateUi(ex.ui).errors).toEqual([]);
      const p = parseUi(ex.ui)!;
      expect(p).not.toBeNull();
      expect(p.blocks.some((b) => b.type === 'alt')).toBe(false);
    });
  for (const ex of examples.invalid)
    it(`негодный: ${ex.why}`, () => {
      expect(validateUi(ex.ui).ok).toBe(false);
      const p = parseUi(ex.ui);
      // либо весь ответ — текстом, либо кривой блок заменён его alt (или выкинут)
      if (p) expect(p.blocks.some((b) => b.type === 'alt') || p.blocks.length < ((ex.ui as { blocks: unknown[] }).blocks ?? []).length).toBe(true);
    });
});

describe('VORDA AI: иконки и кнопки', () => {
  it('все иконки вариантов есть в наборе лаунчера', () => {
    for (const i of AI_ICONS) expect(ICONS, i).toHaveProperty(i);
  });
  const btn = (id: string, args: Record<string, unknown> = {}) => ({ id, args, label: 'x', confirm: null, undo: null, risk: 'none' as const });
  it('команды белого списка → действия интерфейса', () => {
    expect(planAction(btn('fix-with-ai'))).toEqual({ do: 'fix' });
    expect(planAction(btn('tuning', { profile: 'weak' }))).toEqual({ do: 'optimize' });
    expect(planAction(btn('set-memory', { mb: 8192 }))).toEqual({ do: 'set_memory', mb: 8192 });
    expect(planAction(btn('set-memory', { mb: 'много' }))).toBeNull();
    expect(planAction(btn('open-folder', { folder: 'crash-reports' }))).toEqual({ do: 'folder', folder: 'logs' });
    expect(planAction(btn('open-section', { target: 'settings.game.memory' }))).toEqual({ do: 'route', route: 'settings:game' });
    expect(planAction(btn('open-section', { target: 'ai.support' }))).toEqual({ do: 'tab', tab: 'ticket' });
    expect(planAction(btn('open-guide', { guide: 'mixin-apply' }))).toEqual({ do: 'url', url: 'https://playvorda.ru/p/crashes/mixin-apply.html' });
    expect(planAction(btn('open-guide', { guide: '../evil' }))).toBeNull();
    expect(planAction(btn('disable-mod', { file: 'optifine.jar' }))).toEqual({ do: 'core', fix: { type: 'disable-mod', file: 'optifine.jar' } });
    expect(planAction(btn('format-disk'))).toBeNull();
  });
  it('разделы', () => {
    expect(sectionRoute('catalog')).toBe('packs');
    expect(sectionRoute('profile.workshop')).toBe('workshop');
    expect(sectionRoute('unknown')).toBeNull();
  });
  it('подбор сборок (OWNER 04.12): установить, открыть, позвать друга, собрать свою', () => {
    expect(planAction(btn('install-pack', { pack: 'mc-eternal-3' }))).toEqual({ do: 'install', pack: 'mc-eternal-3' });
    expect(planAction(btn('install-pack', { pack: '../../evil' }))).toBeNull();
    expect(planAction(btn('install-pack', {}))).toBeNull();
    expect(planAction(btn('open-pack', { pack: 'rlcraft' }))).toEqual({ do: 'route', route: 'pack:rlcraft' });
    expect(planAction(btn('invite-friend'))).toEqual({ do: 'route', route: 'friends' });
    expect(planAction(btn('build-pack'))).toEqual({ do: 'studio' });
    // Установка меняет диск — только после подтверждения; переходы — сразу
    expect(describePlan({ do: 'install', pack: 'x' }).changes).toBe(true);
    expect(describePlan({ do: 'route', route: 'friends' }).title).toBe('Позвать друга');
    expect(describePlan({ do: 'route', route: 'pack:rlcraft' }).title).toBe('Открыть сборку');
    expect(describePlan({ do: 'studio' }).changes).toBe(false);
  });
});

describe('VORDA AI: показ', () => {
  it('печать потоком растёт и упирается в длину', () => {
    expect(typedChars(500, 0)).toBe(1);
    expect(typedChars(500, 1000)).toBeGreaterThan(80);
    expect(typedChars(50, 10_000)).toBe(50);
  });
  it('жирный и код без HTML', () => {
    expect(inline('Поставь **8 ГБ** в `Настройки`')).toEqual([{ t: 'Поставь ' }, { t: '8 ГБ', b: true }, { t: ' в ' }, { t: 'Настройки', code: true }]);
  });
  it('абзацы и пункты', () => {
    expect(paragraphs('Причина:\n\n- первое\n2. второе')).toEqual([
      { kind: 'p', text: 'Причина:' },
      { kind: 'li', text: 'первое' },
      { kind: 'li', text: 'второе' },
    ]);
  });
});
