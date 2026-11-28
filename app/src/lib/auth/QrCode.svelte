<script lang="ts">
  // QR-код ссылки: тёмные модули на светлом поле (так его читает любая камера), отступ 2 модуля.
  import { encodeQr, qrPath } from '../logic/qr';

  let { text, size = 148, label }: { text: string; size?: number; label: string } = $props();
  const qr = $derived(encodeQr(text));
  const view = $derived(qr.size + 4);
</script>

<svg class="qr" width={size} height={size} viewBox="0 0 {view} {view}" role="img" aria-label={label} shape-rendering="crispEdges">
  <rect width={view} height={view} fill="#f4f2ee" />
  <path d={qrPath(qr)} fill="#0b0b0e" />
</svg>

<style>
  .qr {
    display: block;
    border-radius: 10px;
  }
</style>
