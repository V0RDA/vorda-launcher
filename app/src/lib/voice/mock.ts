// Голосовой в браузере (npm run dev без Tauri): сеть не трогаем — комнат и звонков нет, интерфейс просто рисуется.
export const mockBackend = {
  async api<R>(method: 'GET' | 'POST', route: string): Promise<R> {
    if (method === 'GET' && route === 'voice/state') return { room: null, rings: [] } as R;
    if (route === 'calls/ice') return { iceServers: [] } as R;
    throw Object.assign(new Error('В браузерном режиме голосовой не работает — запусти лаунчер.'), { code: 'mock', status: 503 });
  },
  async call<R>(): Promise<R> {
    return undefined as R;
  },
  async listen(): Promise<() => void> {
    return () => {};
  },
};
