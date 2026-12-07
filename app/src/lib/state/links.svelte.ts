// Ссылки vorda:// (docs/ideas/pack-links.md): ядро шлёт vorda:deep-link, ссылку при старте отдаёт deep_link_pending.
// share — сборка друга (окно «Друг поделился сборкой»), pack — страница каталога, join — сервер, invite — приглашение.
// Слушаем с самого старта: ссылка-приглашение (10 знаков, playvorda.ru/i/<код>) видна даже на экране входа,
// остальные ссылки ждут входа и открываются после него (flush).
import { call, on, INVITE_CODE, type DeepLink } from '../bridge';
import { inviteLink } from '../invite/invite.svelte';
import { app } from './app.svelte';
import { router } from './router.svelte';
import { toasts } from './toasts.svelte';
import { catalogRef } from '../logic/sharedPack';
import { selftestUi } from '../selftest/state.svelte';
import { filmingUi } from '../filming/state.svelte';
import { ui } from './ui.svelte';
import { referral } from './referral.svelte';

class LinksState {
  /** Код ссылки «Друг поделился сборкой» — открыто окно */
  share = $state<string | null>(null);
  #started = false;
  #later: DeepLink[] = [];

  async start() {
    if (this.#started) return;
    this.#started = true;
    void on('deep-link', (l) => this.open(l));
    const pending = await call('deep_link_pending').catch(() => null);
    if (pending) this.open(pending);
  }

  open(l: DeepLink) {
    // ссылка-приглашение: карточка «Стив зовёт тебя в …» — и до входа тоже
    if (l.kind === 'invite' && INVITE_CODE.test(l.code)) return inviteLink.open(l.code);
    if (!app.account) return void this.#later.push(l);
    switch (l.kind) {
      case 'share':
        this.share = l.code;
        break;
      case 'pack':
        // 29.11: лаунчер 2.0.0 делился сборками CurseForge/Modrinth ссылкой на «cf-<id>» / «mr-<id>» — в каталоге VORDA
        // их нет; открываем окно «Друг поделился сборкой» и ставим сборку целиком
        if (catalogRef(l.id)) this.share = l.id;
        else router.go({ name: 'pack', id: l.id });
        break;
      case 'selftest':
        // «Проверка VORDA» (файл VORDA-Проверка.cmd): окно проверки поверх «Настройки → Обновления»
        router.go({ name: 'settings', group: 'updates' });
        selftestUi.show(l.guest);
        break;
      case 'filming':
        // «VORDA Съёмка» (файл VORDA-Съёмка.cmd): окно сразу ставит сборку и мир-сцену для ролика
        filmingUi.show(l.friend);
        break;
      case 'ref':
        // playvorda.ru/r/<код> → «Уже есть VORDA — открыть»: применяем код друга сам и показываем панель «Подарок»
        void referral.applyRemembered(l.code, true);
        break;
      case 'gift':
        ui.giftTab = l.tab;
        if (ui.overlay !== 'referral') ui.open('referral');
        break;
      case 'museum':
        // playvorda.ru/m/<id> → «Открыть в лаунчере»: работа Музея (мир Витрины — 3D и «Скачать мир»). Без Музея в сборке — главная.
        if (import.meta.env.VITE_VORDA_MUSEUM === '1') router.go({ name: 'museum', tab: 'feed', work: l.id });
        else toasts.show({ title: 'Музей скоро', text: 'Эта работа откроется в лаунчере, когда Музей заработает у всех.', icon: 'image' });
        break;
      case 'join':
        toasts.show({ title: `Сервер ${l.server}`, text: 'Добавь его: «Добавить сборку» → «Сервер по IP» — лаунчер подберёт версию и моды.', icon: 'server' });
        break;
      case 'invite':
      case 'link':
        router.go({ name: 'friends' });
        toasts.show({ title: 'Приглашение от друга', text: 'Друг позвал тебя — его пати и статус видно во вкладке «Друзья».', icon: 'friends' });
        break;
    }
  }

  /** После входа: открыть ссылки, пришедшие до него */
  flush() {
    const later = this.#later;
    this.#later = [];
    for (const l of later) this.open(l);
    // «Играть со мной» (docs/handoff/play-link.md): нажатое до входа «Установить и зайти» продолжается само; приглашения
    // нет — подхват того, что страница ссылки запомнила для этого IP (один раз на установку); «Напомнить» — снова следим
    void inviteLink.afterLogin();
    // «Приведи друга»: код из ссылки скачивания, который оставил установщик (pending-ref.json) — один раз
    void call('referral_pending').then((code) => (code ? referral.applyRemembered(code) : undefined)).catch(() => {});
  }
}

export const links = new LinksState();
