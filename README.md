# VORDA Launcher

Лаунчер Minecraft от [VORDA](https://playvorda.ru): сборки модов в один клик, каталог Modrinth и CurseForge,
конструктор своих сборок, проверка совместимости модов, разбор вылетов, игра с друзьями и серверы VORDA.

> **Лицензия:** исходный код VORDA Launcher распространяется только по GNU GPL версии 3
> ([GPL-3.0-only](LICENSE)). Вы можете копировать, изменять и распространять его на условиях этой лицензии.
> Использование товарных знаков VORDA описано отдельно в [BRANDING.md](BRANDING.md) и не ограничивает права,
> предоставленные GPL.

Это исходный код клиента — то, что устанавливается на компьютер игрока:

| Папка | Что внутри |
|---|---|
| `app/` | Лаунчер: интерфейс на Svelte 5 + TypeScript (`app/src`) и ядро на Rust + Tauri 2 (`app/src-tauri`) |
| `installer/` | Установщик для Windows (`VORDA-Setup.exe`): Rust + WebView2, лаунчер упакован внутрь (zstd) |
| `packs/` | Данные, которые ядро вшивает при сборке: рецепты и профили оптимизации, аддоны к модам |
| `ai/`, `docs/` | Общие примеры и тестовые векторы, которые читают тесты |
| `build-all.ps1` | Полная сборка установщика на Windows |

Сайт, игровые серверы, оплата и панели управления — отдельные закрытые проекты; здесь их нет. Лаунчер
общается с ними только через публичный API `https://playvorda.ru/api/`.

Скачать готовый лаунчер: **[playvorda.ru](https://playvorda.ru)**.

## Сборка

Нужны [Node.js](https://nodejs.org) 22+ и [Rust](https://rustup.rs) (stable).

### Windows

Нужен Rust с MSVC (Visual Studio Build Tools, компонент «Разработка классических приложений на C++»).
WebView2 есть в Windows 10/11.

```powershell
cd app
npm ci
npm run tauri dev          # лаунчер в режиме разработки
```

Готовый установщик `dist\VORDA-Setup.exe` (интерфейс → ядро → установщик):

```powershell
powershell -ExecutionPolicy Bypass -File .\build-all.ps1 -Test
```

### Linux

Системные библиотеки Tauri (пример для Ubuntu 22.04+ / Debian 12+):

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev patchelf file xdg-utils
cd app
npm ci
npm run tauri dev          # режим разработки
npx tauri build            # пакеты AppImage и .deb (tauri.linux.conf.json)
```

### Тесты

```bash
cd app && npm test && npm run check      # интерфейс: vitest + svelte-check
cd app/src-tauri && cargo test           # ядро
cd installer && cargo test --workspace   # установщик (Windows)
```

Интерфейс можно открыть и в обычном браузере (`npm run dev`, http://127.0.0.1:1420) — тогда вместо ядра работают
моки из `app/src/lib/bridge/*mock.ts`.

### Вход Microsoft

Ядро берёт Client ID приложения Azure из переменной `VORDA_MSA_CLIENT_ID` во время сборки. Без неё вход Microsoft
в вашей сборке будет недоступен — зарегистрируйте своё приложение в Azure, если он нужен.

## Ссылки

- Сайт: https://playvorda.ru
- Поддержка: [t.me/vordasupport_bot](https://t.me/vordasupport_bot)
- Сообщить об уязвимости: [SECURITY.md](SECURITY.md)
- Как предложить правку: [CONTRIBUTING.md](CONTRIBUTING.md)
- Сторонние компоненты и их лицензии: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)

## Лицензия

© 2026 VORDA. Исходный код этого проекта распространяется по GNU GPL версии 3 только
([GPL-3.0-only](LICENSE)). Сторонние компоненты сохраняют собственные лицензии и уведомления
([THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).

Товарные знаки VORDA и правила использования бренда описаны отдельно в [BRANDING.md](BRANDING.md); эти положения
не ограничивают права, предоставленные GPL.

Движок VORDA для Android — отдельный репозиторий [V0RDA/Amethyst-Android](https://github.com/V0RDA/Amethyst-Android)
(форк Amethyst-Android) под GNU LGPL-3.0; на него эта лицензия не распространяется.

Minecraft — товарный знак Mojang Synergies AB. VORDA не связана с Mojang и Microsoft.

---

## English

**VORDA Launcher** is a Minecraft launcher by [VORDA](https://playvorda.ru): one-click modpacks, Modrinth and
CurseForge catalog, a pack builder, mod compatibility checks, crash analysis, playing with friends and VORDA servers.

**License:** VORDA Launcher source code is distributed under GNU GPL version 3 only
([GPL-3.0-only](LICENSE)). You may copy, modify and redistribute it under that license. VORDA trademarks are
described separately in [BRANDING.md](BRANDING.md); that guidance does not restrict rights granted by the GPL.
Third-party components keep their own licenses and notices ([THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md));
the Android engine fork (V0RDA/Amethyst-Android) is a separate repository under LGPL-3.0.

This repository contains the client only: the launcher (`app/` — Svelte 5 UI + Rust/Tauri 2 core) and the Windows
installer (`installer/`). The website, game servers and payments are separate closed-source projects; the launcher talks
to them via the public API at `https://playvorda.ru/api/`.

Build: Node.js 22+ and stable Rust. `cd app && npm ci && npm run tauri dev` to run, `npx tauri build` for Linux
AppImage/.deb, `build-all.ps1` for the Windows installer. Linux needs the Tauri system libraries listed above.
Microsoft sign-in requires your own Azure client ID in `VORDA_MSA_CLIENT_ID` at build time.

Security issues: see [SECURITY.md](SECURITY.md). The interface and comments are in Russian.
Minecraft is a trademark of Mojang Synergies AB; VORDA is not affiliated with Mojang or Microsoft.
