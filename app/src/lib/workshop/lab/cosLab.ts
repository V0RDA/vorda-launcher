// Витрина косметики для снимков «до/после» (cosmetics-hd, 04.12). Только для разработки: открывается как
// http://127.0.0.1:1420/cos-lab.html, в сборку не входит (vite build берёт index.html).
import '../../design/tokens.css';
import '../../design/base.css';
import { mount } from 'svelte';
import CosLab from './CosLab.svelte';

mount(CosLab, { target: document.getElementById('app')! });
