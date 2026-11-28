import { describe, expect, it, vi } from 'vitest';
import { Layers, type Box, type Layer } from './layers';

// Простое «дерево»: узел содержит себя и своих детей
const box = (...kids: unknown[]): Box & { self: object } => {
  const self = {};
  return { self, contains: (n) => n === self || kids.includes(n) };
};
const layer = (o: Partial<Layer> = {}): Layer & { close: ReturnType<typeof vi.fn> } => ({ el: box(), opener: box(), close: vi.fn(), ...o }) as Layer & { close: ReturnType<typeof vi.fn> };

describe('всплывающие элементы: общий механизм закрытия', () => {
  it('нажатие вне меню закрывает его', () => {
    const L = new Layers();
    const m = layer();
    L.add(m);
    expect(L.pointerDown({})).toBe(1);
    expect(m.close).toHaveBeenCalledOnce();
    expect(L.stack).toEqual([]);
  });

  it('нажатие внутри меню и по кнопке-открывателю не закрывает (кнопка переключит сама)', () => {
    const L = new Layers();
    const inner = {};
    const el = box(inner);
    const opener = box();
    const m = layer({ el, opener });
    L.add(m);
    expect(L.pointerDown(inner)).toBe(0);
    expect(L.pointerDown(opener.self)).toBe(0);
    expect(m.close).not.toHaveBeenCalled();
  });

  it('одновременно открыто только одно меню', () => {
    const L = new Layers();
    const a = layer();
    const b = layer();
    L.add(a);
    L.add(b);
    expect(a.close).toHaveBeenCalledOnce();
    expect(L.stack).toEqual([b]);
  });

  it('модальное окно не закрывается нажатием вне себя, но закрывает открытые меню', () => {
    const L = new Layers();
    const menu = layer();
    const modal = layer({ modal: true });
    L.add(menu);
    L.add(modal);
    expect(menu.close).toHaveBeenCalledOnce();
    expect(L.pointerDown({})).toBe(0);
    expect(modal.close).not.toHaveBeenCalled();
  });

  it('Esc закрывает верхний слой и отдаёт его (для возврата фокуса открывателю)', () => {
    const L = new Layers();
    const modal = layer({ modal: true });
    const menu = layer();
    L.add(modal);
    L.add(menu);
    expect(L.escape()).toBe(menu);
    expect(L.escape()).toBe(modal);
    expect(L.escape()).toBeNull();
  });

  it('Esc не закрывает окно с несохранённым вводом или идущей работой', () => {
    const L = new Layers();
    let busy = true;
    const modal = layer({ modal: true, canDismiss: () => !busy });
    L.add(modal);
    expect(L.escape()).toBe('blocked');
    expect(modal.close).not.toHaveBeenCalled();
    busy = false;
    expect(L.escape()).toBe(modal);
  });

  it('смена раздела / сворачивание закрывают меню, модальные остаются', () => {
    const L = new Layers();
    const menu = layer();
    const modal = layer({ modal: true });
    L.add(modal);
    L.stack.push(menu);
    expect(L.closePopups()).toBe(1);
    expect(L.stack).toEqual([modal]);
  });

  it('повторное удаление безопасно (компонент размонтировался после закрытия)', () => {
    const L = new Layers();
    const m = layer();
    L.add(m);
    L.remove(m);
    L.remove(m);
    expect(L.stack).toEqual([]);
  });
});
