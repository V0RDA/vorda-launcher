<script lang="ts">
  import type { AvatarId } from '../bridge/types';
  import { avatarUrls } from '../state/avatars.svelte';
  /** src — свой загруженный аватар (https://playvorda.ru/api/avatars/<hash>.png); без него — по `user` из общего
   *  справочника (state/avatars), иначе встроенный по id */
  let { id, size = 32, ring = null, src = null, user = null }: { id: AvatarId; size?: number; ring?: 'ok' | 'warn' | null; src?: string | null; user?: string | null } = $props();
  const url = $derived(src ?? (user ? (avatarUrls[user] ?? null) : null));
</script>

<span class="av {ring ?? ''}" class:own={!!url} style:width="{size}px" style:height="{size}px">
  <img src={url ?? `/avatars/${id}.svg`} alt="" width={size} height={size} decoding="async" />
</span>

<style>
  .av {
    position: relative;
    display: inline-block;
    flex: none;
    border-radius: 25%;
    overflow: hidden;
    background: var(--bg-3);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.12);
  }
  .av img {
    width: 100%;
    height: 100%;
    image-rendering: pixelated;
  }
  .av.own img {
    object-fit: cover;
    image-rendering: auto;
  }
  .av.ok {
    box-shadow: 0 0 0 2px var(--ok);
  }
  .av.warn {
    box-shadow: 0 0 0 2px var(--warn);
  }
</style>
