// Голосовой чат: с 2.0.1 — в обычной сборке (в старом лаунчере голос был, игроки его ждут). Главный выключатель —
// сайт (VOICE_ENABLED): пока он выключен, voice/* отвечает 404 и голос нигде не показывается (voice.available).
// Собрать без голоса: `VITE_VORDA_VOICE=0` (и `VORDA_VOICE=0` для ядра) — тогда import() ниже Rollup выкидывает целиком.
export const VOICE_ON: boolean = import.meta.env.VITE_VORDA_VOICE !== '0';

export const loadVoice = VOICE_ON ? () => import('./voice.svelte') : null;
export const loadVoiceDock = VOICE_ON ? () => import('./VoiceDock.svelte') : null;
export const loadVoiceSettings = VOICE_ON ? () => import('./VoiceSettings.svelte') : null;
