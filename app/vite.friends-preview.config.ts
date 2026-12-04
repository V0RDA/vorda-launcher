// ВРЕМЕННО (friends-v2, 04.12): превью «Друзей», пока pages/Quests.svelte (quests-v2) не готов. Удалить после проверки.
import { defineConfig, mergeConfig } from 'vite';
import { existsSync } from 'node:fs';
import base from './vite.config';
const STUB = 'C:/Users/Player/AppData/Local/Temp/claude/4f6f5b75aaff079b/1627a5bd-afa4-481e-a2d1-0a091824c0a9/scratchpad/friends-preview/QuestsStub.svelte';
export default mergeConfig(base as never, defineConfig({
  plugins: [{ name: 'quests-stub', enforce: 'pre', resolveId(id) { if (id.endsWith('pages/Quests.svelte') && !existsSync(new URL('./src/pages/Quests.svelte', import.meta.url))) return STUB; return null; } }],
  server: { fs: { allow: ['..', 'C:/Users/Player/AppData/Local/Temp/claude/4f6f5b75aaff079b/1627a5bd-afa4-481e-a2d1-0a091824c0a9/scratchpad'] } },
}));
