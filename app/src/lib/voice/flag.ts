// Голосовой чат: внутренний флаг до выкладки, как у «Смотреть друга». Включается при сборке: `VITE_VORDA_VOICE=1`
// (и `VORDA_VOICE=1` для ядра — мост мода и маршруты voice/*; на сайте — VOICE_ENABLED).
// Без флага панель, настройки и WebRTC не попадают в бандл: import() ниже Rollup выкидывает целиком.
export const VOICE_ON: boolean = import.meta.env.VITE_VORDA_VOICE === '1';

export const loadVoice = VOICE_ON ? () => import('./voice.svelte') : null;
export const loadVoiceDock = VOICE_ON ? () => import('./VoiceDock.svelte') : null;
export const loadVoiceSettings = VOICE_ON ? () => import('./VoiceSettings.svelte') : null;
