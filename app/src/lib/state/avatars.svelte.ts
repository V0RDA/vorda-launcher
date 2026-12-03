// Загруженные аватарки игроков (01.12, владелец: «чтобы везде аватарки синхронизировались — и в заявках, и в друзьях,
// и в чатах»). Сайт отдаёт ссылку в списке друзей (и в заявках); здесь — общий справочник id → картинка, и компонент
// Avatar с `user` берёт её сам там, где у объекта ссылки нет (чат, пати, приглашение, лобби).
export const avatarUrls = $state<Record<string, string>>({});

const URL_RE = /^https:\/\/playvorda\.ru\/api\/avatars\/[0-9a-f]{32}\.png$/;

/** Запомнить загруженную аватарку игрока; null/пусто — у него встроенная, прежнюю забыть */
export function rememberAvatar(id: string | null | undefined, url: string | null | undefined) {
  if (!id) return;
  if (url && URL_RE.test(url)) {
    if (avatarUrls[id] !== url) avatarUrls[id] = url;
  } else if (url === null && id in avatarUrls) {
    delete avatarUrls[id];
  }
}
