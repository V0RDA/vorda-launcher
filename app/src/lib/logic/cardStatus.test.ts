import { describe, expect, it } from 'vitest';
import { cardStatus } from './cardStatus';

describe('статус-чип карточки', () => {
  it('установка важнее всего', () => expect(cardStatus({ status: 'installing', progress: 0.45, verdict: 'fatal' })).toMatchObject({ kind: 'busy', label: 'Ставим 45%' }));
  it('fatal ядра — «Не запустится» всегда, даже если сборку ни разу не запускали', () => {
    expect(cardStatus({ status: 'ready', verdict: 'fatal', verdictText: 'Не хватает мода emi' })).toMatchObject({ kind: 'bad', label: 'Не запустится', hint: 'Не хватает мода emi' });
  });
  it('L10: warning без вылета — не «Может не запуститься», а «Готова к запуску»', () => {
    const chip = cardStatus({ status: 'ready', verdict: 'warning', verdictText: 'JEI стоит дважды' });
    expect(chip).toMatchObject({ kind: 'ok', label: 'Готова к запуску' });
    expect(chip?.hint).toMatch(/замечания/);
    expect(cardStatus({ status: 'update', verdict: 'warning' })?.label).toBe('Есть обновление');
  });
  it('L10: warning после вылета этой сборки — «Может не запуститься» с причиной', () => {
    expect(cardStatus({ status: 'ready', verdict: 'warning', verdictText: 'JEI стоит дважды', crashed: true })).toMatchObject({ kind: 'warn', label: 'Может не запуститься', hint: 'Игра уже вылетала: JEI стоит дважды' });
    // вылет без замечаний проверки — не выдумываем предупреждение
    expect(cardStatus({ status: 'ready', verdict: 'ok', crashed: true })?.label).toBe('Готова к запуску');
  });
  it('починка, в игре, обновление, готова', () => {
    expect(cardStatus({ status: 'error', error: 'Не скачались 3 мода' })).toMatchObject({ kind: 'bad', label: 'Нужна починка', hint: 'Не скачались 3 мода' });
    // жалоба игрока (22.11): закрытые автором моды — не «починка», а «скачай вручную»
    expect(cardStatus({ status: 'error', error: 'Скачай вручную: 1 мод — автор запретил раздачу через лаунчеры' })).toMatchObject({ kind: 'bad', label: 'Скачай вручную' });
    expect(cardStatus({ status: 'running', verdict: 'fatal' })?.label).toBe('В игре');
    expect(cardStatus({ status: 'update', verdict: 'ok' })?.label).toBe('Есть обновление');
    expect(cardStatus({ status: 'ready', verdict: 'ok' })?.label).toBe('Готова к запуску');
    expect(cardStatus({ status: 'ready' })).toBeNull();
  });
  it('каталог — потянет ли ПК', () => {
    expect(cardStatus({ status: 'catalog', fit: 'good' })?.label).toBe('Потянет твой ПК');
    expect(cardStatus({ status: 'catalog', fit: 'bad' })?.kind).toBe('bad');
    expect(cardStatus({ status: 'catalog', fit: 'unknown' })).toBeNull();
  });
});
