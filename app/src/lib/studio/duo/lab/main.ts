// Стенд «Студия вдвоём» (duo-lab.html, только для разработки): два лаунчера в одном окне на настоящих сессиях
// (DuoSession + ядро-мок), канал — как по сети (JSON + проверка parseMsg). В сборку приложения не входит.
import '../../../design/tokens.css';
import '../../../design/base.css';
import { mount } from 'svelte';
import Lab from './Lab.svelte';

mount(Lab, { target: document.getElementById('app')! });
