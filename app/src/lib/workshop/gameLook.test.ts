import { beforeEach, describe, expect, it, vi } from 'vitest';
import { DEFAULT_LOOK, modLook, type Look } from './look';

const reply = vi.hoisted(() => ({ value: null as { wardrobe: object; at: number } | null }));
vi.mock('../bridge', () => ({ call: vi.fn(async () => reply.value) }));
import { LOOK_FROM_GAME, mergeGameLook, pullGameLook } from './gameLook';

// тесты идут в node: своё хранилище и окно-событийник
const store = new Map<string, string>();
vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, String(v)), removeItem: (k: string) => void store.delete(k), clear: () => store.clear() });
vi.stubGlobal('window', new EventTarget());

const PNG = 'data:image/png;base64,iVBORw0KGgo=';
const mine: Look = { ...DEFAULT_LOOK, skin: 'arcanist', hat: 'cap', aura: 'stars', scene: 'night', skinPlus: { v: 1, hair: 'hair-messy' } };

/** Как мод пишет файл после «Надеть» в игре: весь Look, новые id — в extended. */
function fromGame(look: Look, slot: string, id: string) {
  const w = modLook(look) as unknown as { extended: Record<string, string> };
  w.extended[slot] = id;
  return { ...w, customSkin: '' };
}

describe('образ из игры (08.12)', () => {
  it('вещи — из игры, сцена и Skin+ — из лаунчера', () => {
    const n = mergeGameLook(mine, fromGame(mine, 'aura', 'flame'))!;
    expect(n.aura).toBe('flame');
    expect(n.hat).toBe('cap');
    expect(n.skin).toBe('arcanist');
    expect(n.scene).toBe('night');
    expect(n.skinPlus).toEqual({ v: 1, hair: 'hair-messy' });
  });

  it('скин аккаунта и нарисованный лаунчером скин возвращаются своими id', () => {
    const account = mergeGameLook(DEFAULT_LOOK, fromGame(DEFAULT_LOOK, 'hat', 'cap'))!;
    expect(account.skin).toBe('account');
    expect(account.hat).toBe('cap');
    const gen: Look = { ...DEFAULT_LOOK, skin: 'knight' };
    const n = mergeGameLook(gen, modLook(gen, PNG))!;
    expect(n.skin).toBe('knight');
    expect(n.customSkin).toBeUndefined();
  });

  it('свой PNG — из лаунчера (в файле мода он пережат)', () => {
    const own: Look = { ...DEFAULT_LOOK, skin: 'custom', customSkin: PNG + 'AAAA' };
    const file = { ...modLook(own), customSkin: PNG };
    expect(mergeGameLook(own, file)!.customSkin).toBe(PNG + 'AAAA');
  });

  it('испорченный файл — ничего', () => {
    expect(mergeGameLook(mine, { version: 7 })).toBeNull();
    expect(mergeGameLook(mine, null)).toBeNull();
  });

  describe('pullGameLook', () => {
    beforeEach(() => {
      localStorage.clear();
      localStorage.setItem('vorda.workshop.look', JSON.stringify(mine));
    });

    it('новее — сохраняет образ и говорит Мастерской; то же второй раз — нет', async () => {
      const seen = vi.fn();
      window.addEventListener(LOOK_FROM_GAME, seen);
      reply.value = { wardrobe: fromGame(mine, 'cape', 'dragon'), at: 5000 };
      const n = await pullGameLook();
      expect(n?.cape).toBe('dragon');
      expect(JSON.parse(localStorage.getItem('vorda.workshop.look')!).cape).toBe('dragon');
      expect(seen).toHaveBeenCalledTimes(1);
      expect(await pullGameLook()).toBeNull();
      expect(seen).toHaveBeenCalledTimes(1);
      window.removeEventListener(LOOK_FROM_GAME, seen);
    });

    it('нет образа из игры — сохранённый не трогается', async () => {
      reply.value = null;
      expect(await pullGameLook()).toBeNull();
      expect(JSON.parse(localStorage.getItem('vorda.workshop.look')!).aura).toBe('stars');
    });
  });
});
