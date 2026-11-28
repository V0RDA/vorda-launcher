import { describe, expect, it } from 'vitest';
import { DEFAULT_LOOK, migrateAccountSkin, modLook, normalizeLook, onlyOwned } from './look';

// 29.11 «пропадают скины»: мод Nexus надевал «explorer» поверх скина Ely.by/Microsoft (docs/reports/skins-vanish-28-11.md)
describe('скин аккаунта по умолчанию', () => {
  it('образ по умолчанию не заменяет скин аккаунта; старым модам — explorer, моду 1.5.3 — extended.skin «account»', () => {
    expect(DEFAULT_LOOK.skin).toBe('account');
    const m = modLook({ ...DEFAULT_LOOK, hat: 'wizard' }, 'data:image/png;base64,AAAA');
    expect(m.skin).toBe('explorer');
    expect(m.extended.skin).toBe('account');
    expect(m.customSkin).toBeUndefined();
    expect(m.hat).toBe('wizard');
  });

  it('сохранённый «account» читается, не срезается как «не куплено»', () => {
    const n = normalizeLook({ ...DEFAULT_LOOK, skin: 'account' }, () => false);
    expect(n?.skin).toBe('account');
    expect(onlyOwned({ ...DEFAULT_LOOK, skin: 'account' }, () => false).skin).toBe('account');
    expect(onlyOwned({ ...DEFAULT_LOOK, skin: 'sakura' }, () => false).skin).toBe('account');
  });

  it('один раз переводим прежний «explorer» в скин аккаунта; после — выбор игрока не трогаем', () => {
    const old = { ...DEFAULT_LOOK, skin: 'explorer', cape: 'aurora' };
    const first = migrateAccountSkin(old, false);
    expect(first).toEqual({ look: { ...old, skin: 'account' }, changed: true });
    expect(migrateAccountSkin(old, true).changed).toBe(false);
    expect(migrateAccountSkin({ ...old, skin: 'sakura' }, false).changed).toBe(false);
  });
});
