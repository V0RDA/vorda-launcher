<script lang="ts">
  // Этап 2 (флаг VITE_VORDA_STUDIO_CATALOG, flag.ts): заявка в каталог VORDA с модерацией командой.
  // Без флага компонент в бандл не попадает.
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { api } from './api';

  let { slug, locked }: { slug: string; locked: boolean } = $props();
  let busy = $state(false);

  async function submit() {
    busy = true;
    try {
      const path = await api.submission(slug);
      toasts.ok('Заявка собрана', path, { label: 'Показать', run: () => void api.openOut(slug) });
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    } finally {
      busy = false;
    }
  }
</script>

<section class="card">
  <div class="hd"><h4>Каталог VORDA</h4><span class="grow"></span><span class="tag gold">с модерацией</span></div>
  <div class="pad stack">
    <p class="small muted">Лаунчер соберёт заявку: файл сборки (моды — ссылками на Modrinth), описание, скриншоты, итоги проверок. Команда проверит сборку на стенде и добавит в каталог — тогда появится значок «Проверено VORDA». Отправка с сайта пока не подключена: заявка сохраняется папкой, её передаёшь команде.</p>
    <div class="row">
      <button class="btn primary" disabled={locked || busy} onclick={submit}><Icon name="send" size={15} />{busy ? 'Собираю…' : 'Собрать заявку'}</button>
      <button class="btn sm ghost" onclick={() => api.openOut(slug)}><Icon name="folder" size={14} />Папка выпуска</button>
    </div>
  </div>
</section>
