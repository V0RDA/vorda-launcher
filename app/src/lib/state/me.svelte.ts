// Мой аватар — один на весь лаунчер: шапка (shell/MeAvatar), меню аккаунта и профиль берут его отсюда.
// Профиль после смены аватара пишет сюда сразу — шапка обновляется без перезагрузки и без второго запроса.
import { call, type AvatarId } from '../bridge';
import { app } from './app.svelte';
import { rememberAvatar } from './avatars.svelte';

class Me {
  /** свой загруженный (https://playvorda.ru/api/avatars/<hash>.png); null — встроенный по `avatar` */
  avatarUrl = $state<string | null>(null);
  /** встроенный; undefined — ещё не знаем, берём из аккаунта */
  preset = $state<AvatarId | undefined>(undefined);
  get avatar(): AvatarId {
    return this.preset ?? app.account?.avatar ?? 'traveler';
  }
  private loadedFor: string | null = null;

  /** Подтянуть с сайта один раз на аккаунт (шапка зовёт при входе). */
  async load(force = false) {
    const id = app.account?.id ?? null;
    if (!id || (!force && this.loadedFor === id)) return;
    this.loadedFor = id;
    try {
      const p = await call('profile_full', {});
      this.set(p.avatar, p.avatarUrl);
    } catch {
      this.loadedFor = null;
    }
  }

  set(preset: AvatarId, url: string | null) {
    this.preset = preset;
    this.avatarUrl = url;
    // свой аватар — и в общий справочник: пати, лобби, чаты рисуют меня по id (Avatar user=…), а не только шапка
    rememberAvatar(app.account?.id ?? null, url);
  }
}

export const me = new Me();
