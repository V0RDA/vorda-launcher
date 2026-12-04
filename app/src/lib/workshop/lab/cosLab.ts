// Витрина косметики для снимков «до/после» (cosmetics-hd, 04.12). Только для разработки: открывается как
// http://127.0.0.1:1420/cos-lab.html, в сборку не входит (vite build берёт index.html).
import '../../design/tokens.css';
import '../../design/base.css';
import { mount } from 'svelte';
import CosLab from './CosLab.svelte';
import Bench from './Bench.svelte';

// ?row=bench — замер манекена (полный образ и танец), ?engine=gl — WebGL2-манекен
const bench = new URLSearchParams(location.search).get('row') === 'bench';
mount(bench ? Bench : CosLab, { target: document.getElementById('app')! });
