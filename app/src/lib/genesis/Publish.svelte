<script lang="ts">
  // Публикация в «Сделано игроками»: описание (VORDA AI может написать сам), теги, отправка на проверку.
  // Модерация — на сайте (site/lib/genesis-store.mjs): автопроверки + очередь команды; отказ — с причиной.
  import { untrack } from 'svelte';
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import type { Project } from './types';

  let { project, id, onclose }: { project: Project; id: string; onclose: () => void } = $props();
  let description = $state(untrack(() => project.description ?? ''));
  let tags = $state<string[]>([]);
  let writing = $state(false);
  let sending = $state(false);
  const TAGS = ['хоррор', 'босс', 'NPC', 'квест', 'зелья', 'оружие', 'броня', 'руды', 'питомец', 'магия', 'катсцены', 'для компании'];

  async function write() {
    writing = true;
    try {
      const r = await call('genesis_describe', { project });
      description = r.description;
      tags = [...new Set([...tags, ...r.tags])].slice(0, 5);
    } catch (e) {
      toasts.error('VORDA AI не ответил', e instanceof Error ? e.message : String(e));
    } finally {
      writing = false;
    }
  }
  async function send() {
    sending = true;
    try {
      await call('genesis_publish', { id, description: description.trim(), tags });
      toasts.ok('Отправлено на проверку', 'Обычно проверка занимает до суток. Ответ придёт в уведомления.');
      onclose();
    } catch (e) {
      toasts.error('Не отправилось', e instanceof Error ? e.message : String(e));
    } finally {
      sending = false;
    }
  }
</script>

<Sheet title="Опубликовать «{project.name}»" {onclose} width={480}>
  <div class="pb">
    <label class="lbl" for="gd">Описание для каталога</label>
    <textarea id="gd" class="input" rows="6" maxlength="600" bind:value={description} placeholder="Что внутри и чем интересно"></textarea>
    <button class="btn" onclick={write} disabled={writing}><Icon name="ai" size={16} />{writing ? 'VORDA AI пишет…' : 'Пусть VORDA AI напишет'}</button>
    <span class="lbl">Теги (до 5)</span>
    <div class="tg">
      {#each TAGS as t (t)}
        <button class="chip" class:on={tags.includes(t)} onclick={() => (tags = tags.includes(t) ? tags.filter((x) => x !== t) : tags.length < 5 ? [...tags, t] : tags)}>{t}</button>
      {/each}
    </div>
    <p class="note"><Icon name="shield" size={14} />Перед публикацией проект проверяют: баланс для серверов, тексты и имена (без чужих брендов и персонажей). Установка у других — бесплатна и безопасна: проект — это данные.</p>
    <button class="btn ac send" onclick={send} disabled={sending || description.trim().length < 20}><Icon name="send" size={16} />{sending ? 'Отправляю…' : 'Отправить на проверку'}</button>
  </div>
</Sheet>

<style>
  .pb {
    display: grid;
    gap: 10px;
    padding: 4px 2px;
  }
  textarea {
    resize: vertical;
    min-height: 120px;
    font: inherit;
    line-height: 1.45;
  }
  .tg {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .note {
    display: flex;
    gap: 8px;
    margin: 4px 0;
    font-size: 12.5px;
    color: var(--ink-3);
    line-height: 1.45;
  }
  .send {
    justify-self: start;
  }
</style>
