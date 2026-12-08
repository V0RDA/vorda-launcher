# Сторонние компоненты / Third-party notices

VORDA Launcher использует открытые библиотеки. Ниже — их список с лицензиями, собранный из файлов блокировки
(`package-lock.json`, `Cargo.lock`) и метаданных пакетов. Полные тексты лицензий лежат в самих пакетах
(npm: `node_modules/<пакет>/LICENSE*`; cargo: `~/.cargo/registry/src/*/<крейт>-<версия>/LICENSE*`).

VORDA Launcher uses open-source libraries listed below with their licenses, collected from the lock files and package
metadata. Full license texts ship with each package.

Шрифты (`app/public/fonts`, `installer/ui/fonts`): Unbounded, Onest, Monocraft — SIL Open Font License 1.1 (тексты лицензий лежат рядом со шрифтами в `app/public/fonts`).

authlib-injector (вход через Ely.by) в репозитории нет: ядро скачивает его при первом запуске и сверяет SHA-256 (`app/src-tauri/src/game_accounts/authlib.rs`). Он распространяется под AGPL-3.0 своими авторами.

## Сводка лицензий

| Лицензия | Пакетов |
|---|---|
| не найдена локально (см. crates.io) | 379 |
| MIT OR Apache-2.0 | 251 |
| MIT | 168 |
| Apache-2.0 OR MIT | 65 |
| Unicode-3.0 | 36 |
| MPL-2.0 | 20 |
| MIT/Apache-2.0 | 11 |
| Unlicense OR MIT | 10 |
| Apache-2.0 | 8 |
| BSD-3-Clause | 8 |
| ISC | 4 |
| MIT OR Apache-2.0 OR Zlib | 4 |
| Unlicense/MIT | 4 |
| Zlib | 3 |
| Apache-2.0 AND MIT | 2 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 2 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 2 |
| 0BSD | 1 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| BSD-3-Clause AND MIT | 1 |
| BSD-3-Clause/MIT | 1 |
| MIT OR Apache-2.0 OR BSD-1-Clause (по crates.io) | 1 |
| Apache-2.0 / MIT | 1 |
| MIT OR Apache-2.0 (по crates.io) | 1 |
| Apache-2.0 AND ISC | 1 |
| Apache-2.0 OR ISC OR MIT | 1 |
| Apache-2.0 OR BSL-1.0 | 1 |
| Zlib OR Apache-2.0 OR MIT | 1 |
| BSD-3-Clause AND BSD-2-Clause | 1 |

## Интерфейс лаунчера (npm)

Пакеты из `app/package-lock.json`. «Сборка» — нужны только для сборки интерфейса (в установщик попадает лишь собранный код из `dependencies` и рантайм Svelte).

| Пакет | Версия | Лицензия | Где |
|---|---|---|---|
| @emnapi/core | 2.0.0-beta.2 | MIT | сборка (необяз.) |
| @emnapi/runtime | 2.0.0-beta.2 | MIT | сборка (необяз.) |
| @emnapi/wasi-threads | 2.2.0 | MIT | сборка (необяз.) |
| @jridgewell/gen-mapping | 0.3.13 | MIT | сборка |
| @jridgewell/remapping | 2.3.5 | MIT | сборка |
| @jridgewell/resolve-uri | 3.1.3 | MIT | сборка |
| @jridgewell/sourcemap-codec | 1.6.0 | MIT | сборка |
| @jridgewell/trace-mapping | 0.3.31 | MIT | сборка |
| @napi-rs/wasm-runtime | 1.2.6 | MIT | сборка (необяз.) |
| @oxc-project/types | 0.156.0 | MIT | сборка |
| @rolldown/binding-android-arm-eabi | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-android-arm64 | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-darwin-arm64 | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-darwin-x64 | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-freebsd-x64 | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-linux-arm-gnueabihf | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-linux-arm64-gnu | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-linux-arm64-musl | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-linux-ppc64-gnu | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-linux-s390x-gnu | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-linux-x64-gnu | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-linux-x64-musl | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-openharmony-arm64 | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-wasm32-wasi | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-win32-arm64-msvc | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/binding-win32-x64-msvc | 1.2.19 | MIT | сборка (необяз.) |
| @rolldown/pluginutils | 1.1.1 | MIT | сборка |
| @standard-schema/spec | 1.1.0 | MIT | сборка |
| @sveltejs/acorn-typescript | 1.0.13 | MIT | сборка |
| @sveltejs/load-config | 0.2.3 | MIT | сборка |
| @sveltejs/vite-plugin-svelte | 7.3.1 | MIT | сборка |
| @tauri-apps/api | 2.12.5 | Apache-2.0 OR MIT | приложение |
| @tauri-apps/cli | 2.12.6 | Apache-2.0 OR MIT | сборка |
| @tauri-apps/cli-darwin-arm64 | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-darwin-x64 | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-linux-arm-gnueabihf | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-linux-arm64-gnu | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-linux-arm64-musl | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-linux-riscv64-gnu | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-linux-x64-gnu | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-linux-x64-musl | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-win32-arm64-msvc | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-win32-ia32-msvc | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tauri-apps/cli-win32-x64-msvc | 2.12.6 | Apache-2.0 OR MIT | сборка (необяз.) |
| @tybys/wasm-util | 0.10.5 | MIT | сборка (необяз.) |
| @types/chai | 5.2.3 | MIT | сборка |
| @types/deep-eql | 4.0.2 | MIT | сборка |
| @types/estree | 1.0.10 | MIT | сборка |
| @vitest/expect | 4.1.12 | MIT | сборка |
| @vitest/mocker | 4.1.12 | MIT | сборка |
| @vitest/pretty-format | 4.1.12 | MIT | сборка |
| @vitest/runner | 4.1.12 | MIT | сборка |
| @vitest/snapshot | 4.1.12 | MIT | сборка |
| @vitest/spy | 4.1.12 | MIT | сборка |
| @vitest/utils | 4.1.12 | MIT | сборка |
| acorn | 8.19.0 | MIT | сборка |
| aria-query | 5.3.1 | Apache-2.0 | сборка |
| assertion-error | 2.0.1 | MIT | сборка |
| axobject-query | 4.1.0 | Apache-2.0 | сборка |
| chai | 6.3.0 | MIT | сборка |
| chokidar | 4.0.3 | MIT | сборка |
| clsx | 2.1.1 | MIT | сборка |
| convert-source-map | 2.0.0 | MIT | сборка |
| deepmerge | 4.3.1 | MIT | сборка |
| detect-libc | 2.1.2 | Apache-2.0 | сборка |
| devalue | 5.9.4 | MIT | сборка |
| es-module-lexer | 2.3.2 | MIT | сборка |
| esm-env | 1.2.2 | MIT | сборка |
| esrap | 2.4.2 | MIT | сборка |
| estree-walker | 3.0.3 | MIT | сборка |
| expect-type | 1.4.0 | Apache-2.0 | сборка |
| fdir | 6.5.0 | MIT | сборка |
| fsevents | 2.3.3 | MIT | сборка (необяз.) |
| is-reference | 3.0.3 | MIT | сборка |
| lightningcss | 1.33.0 | MPL-2.0 | сборка |
| lightningcss-android-arm64 | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-darwin-arm64 | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-darwin-x64 | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-freebsd-x64 | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-linux-arm-gnueabihf | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-linux-arm64-gnu | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-linux-arm64-musl | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-linux-x64-gnu | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-linux-x64-musl | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-win32-arm64-msvc | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| lightningcss-win32-x64-msvc | 1.33.0 | MPL-2.0 | сборка (необяз.) |
| locate-character | 3.0.0 | MIT | сборка |
| magic-string | 0.30.21 | MIT | сборка |
| magic-string | 1.4.5 | MIT | сборка |
| mri | 1.2.0 | MIT | сборка |
| nanoid | 3.3.20 | MIT | сборка |
| obug | 2.2.1 | MIT | сборка |
| pathe | 2.0.3 | MIT | сборка |
| picocolors | 1.1.1 | ISC | сборка |
| picomatch | 4.0.7 | MIT | сборка |
| postcss | 8.5.33 | MIT | сборка |
| readdirp | 4.1.2 | MIT | сборка |
| rolldown | 1.2.19 | MIT | сборка |
| sade | 1.8.1 | MIT | сборка |
| siginfo | 2.0.0 | ISC | сборка |
| source-map-js | 1.2.3 | BSD-3-Clause | сборка |
| stackback | 0.0.2 | MIT | сборка |
| std-env | 4.3.0 | MIT | сборка |
| svelte | 5.58.0 | MIT | сборка |
| svelte-check | 4.7.8 | MIT | сборка |
| tinybench | 2.9.0 | MIT | сборка |
| tinyexec | 1.3.1 | MIT | сборка |
| tinyglobby | 0.2.17 | MIT | сборка |
| tinyrainbow | 3.2.0 | MIT | сборка |
| tslib | 2.9.1 | 0BSD | сборка (необяз.) |
| typescript | 5.9.3 | Apache-2.0 | сборка |
| vite | 8.3.8 | MIT | сборка |
| vitefu | 1.1.4 | MIT | сборка |
| vitest | 4.1.12 | MIT | сборка |
| why-is-node-running | 2.3.0 | MIT | сборка |
| zimmerframe | 1.1.5 | MIT | сборка |

## Ядро лаунчера (Rust)

Пакеты из `app/src-tauri/Cargo.lock`.

| Крейт | Версия | Лицензия |
|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| aead | 0.5.2 | MIT OR Apache-2.0 |
| aes | 0.9.4 | не найдена локально (см. crates.io) |
| aho-corasick | 1.1.5 | Unlicense OR MIT |
| alloc-no-stdlib | 3.0.0 | BSD-3-Clause |
| alloc-stdlib | 0.3.0 | BSD-3-Clause |
| android_system_properties | 0.1.6 | не найдена локально (см. crates.io) |
| anyhow | 1.0.104 | MIT OR Apache-2.0 |
| arbitrary | 1.5.0 | не найдена локально (см. crates.io) |
| asn1-rs | 0.7.2 | MIT OR Apache-2.0 |
| asn1-rs-derive | 0.6.0 | MIT OR Apache-2.0 |
| asn1-rs-impl | 0.2.0 | MIT/Apache-2.0 |
| async-broadcast | 0.7.2 | не найдена локально (см. crates.io) |
| async-channel | 2.5.0 | не найдена локально (см. crates.io) |
| async-compression | 0.4.52 | MIT OR Apache-2.0 |
| async-executor | 1.14.1 | не найдена локально (см. crates.io) |
| async-io | 2.6.0 | не найдена локально (см. crates.io) |
| async-lock | 3.5.0 | не найдена локально (см. crates.io) |
| async-process | 2.5.0 | не найдена локально (см. crates.io) |
| async-recursion | 1.2.0 | не найдена локально (см. crates.io) |
| async-signal | 0.2.14 | не найдена локально (см. crates.io) |
| async-task | 4.7.1 | не найдена локально (см. crates.io) |
| async-trait | 0.1.92 | не найдена локально (см. crates.io) |
| atk | 0.18.2 | не найдена локально (см. crates.io) |
| atk-sys | 0.18.2 | не найдена локально (см. crates.io) |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT |
| autocfg | 1.5.1 | Apache-2.0 OR MIT |
| base64 | 0.21.7 | не найдена локально (см. crates.io) |
| base64 | 0.23.1 | MIT OR Apache-2.0 |
| base64ct | 1.8.3 | Apache-2.0 OR MIT |
| bit-set | 0.8.0 | Apache-2.0 OR MIT |
| bit-set | 0.11.1 | не найдена локально (см. crates.io) |
| bit-vec | 0.8.0 | Apache-2.0 OR MIT |
| bit-vec | 0.9.1 | Apache-2.0 OR MIT |
| bit-vec | 0.10.2 | не найдена локально (см. crates.io) |
| bitflags | 1.3.2 | не найдена локально (см. crates.io) |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |
| block-buffer | 0.12.1 | не найдена локально (см. crates.io) |
| block-padding | 0.4.2 | не найдена локально (см. crates.io) |
| block2 | 0.6.2 | не найдена локально (см. crates.io) |
| blocking | 1.7.0 | не найдена локально (см. crates.io) |
| brotli | 9.1.2 | BSD-3-Clause AND MIT |
| brotli-decompressor | 6.3.1 | BSD-3-Clause/MIT |
| bs58 | 0.5.1 | MIT/Apache-2.0 |
| bumpalo | 3.20.4 | не найдена локально (см. crates.io) |
| bytemuck | 1.25.2 | не найдена локально (см. crates.io) |
| byteorder | 1.5.0 | Unlicense OR MIT |
| bytes | 1.12.1 | MIT |
| cairo-rs | 0.18.5 | не найдена локально (см. crates.io) |
| cairo-sys-rs | 0.18.2 | не найдена локально (см. crates.io) |
| camino | 1.2.6 | MIT OR Apache-2.0 |
| cargo-platform | 0.1.9 | MIT OR Apache-2.0 |
| cargo_metadata | 0.19.2 | MIT |
| cargo_toml | 1.0.1 | Apache-2.0 OR MIT |
| cbc | 0.2.1 | не найдена локально (см. crates.io) |
| cc | 1.11.2 | MIT OR Apache-2.0 |
| cesu8 | 1.1.0 | не найдена локально (см. crates.io) |
| cfb | 0.14.0 | MIT |
| cfg-expr | 0.15.8 | не найдена локально (см. crates.io) |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| cfg_aliases | 0.2.2 | MIT |
| chacha20 | 0.9.1 | Apache-2.0 OR MIT |
| chacha20 | 0.10.2 | MIT OR Apache-2.0 |
| chacha20poly1305 | 0.10.1 | Apache-2.0 OR MIT |
| chrono | 0.4.45 | MIT OR Apache-2.0 |
| cipher | 0.4.4 | MIT OR Apache-2.0 |
| cipher | 0.5.2 | не найдена локально (см. crates.io) |
| cmov | 0.5.4 | не найдена локально (см. crates.io) |
| combine | 4.6.9 | не найдена локально (см. crates.io) |
| compression-codecs | 0.4.47 | MIT OR Apache-2.0 |
| compression-core | 0.4.34 | MIT OR Apache-2.0 |
| concurrent-queue | 2.5.0 | не найдена локально (см. crates.io) |
| const-oid | 0.9.6 | Apache-2.0 OR MIT |
| const-oid | 0.10.3 | не найдена локально (см. crates.io) |
| const-random | 0.1.18 | не найдена локально (см. crates.io) |
| const-random-macro | 0.1.16 | не найдена локально (см. crates.io) |
| cookie | 0.18.2 | MIT OR Apache-2.0 |
| core-foundation | 0.10.1 | не найдена локально (см. crates.io) |
| core-foundation-sys | 0.8.7 | не найдена локально (см. crates.io) |
| core-graphics | 0.25.0 | не найдена локально (см. crates.io) |
| core-graphics-types | 0.2.0 | не найдена локально (см. crates.io) |
| cpubits | 0.1.1 | не найдена локально (см. crates.io) |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 |
| crc32fast | 1.5.5 | MIT OR Apache-2.0 |
| crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 |
| crunchy | 0.2.4 | не найдена локально (см. crates.io) |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |
| crypto-common | 0.2.2 | не найдена локально (см. crates.io) |
| cssparser | 0.37.0 | MPL-2.0 |
| cssparser | 0.38.0 | не найдена локально (см. crates.io) |
| cssparser-macros | 0.7.1 | MPL-2.0 |
| ctor | 1.0.14 | Apache-2.0 OR MIT |
| ctutils | 0.4.8 | не найдена локально (см. crates.io) |
| curve25519-dalek | 4.1.3 | BSD-3-Clause |
| curve25519-dalek-derive | 0.1.1 | MIT/Apache-2.0 |
| darling | 0.24.1 | MIT |
| darling_core | 0.24.1 | MIT |
| darling_macro | 0.24.1 | MIT |
| data-encoding | 2.11.1 | MIT |
| dbus | 0.9.12 | не найдена локально (см. crates.io) |
| der | 0.7.10 | Apache-2.0 OR MIT |
| der-parser | 10.0.0 | MIT OR Apache-2.0 |
| deranged | 0.5.9 | MIT OR Apache-2.0 |
| derive_arbitrary | 1.5.0 | не найдена локально (см. crates.io) |
| derive_more | 2.1.1 | MIT |
| derive_more-impl | 2.1.1 | MIT |
| digest | 0.10.7 | MIT OR Apache-2.0 |
| digest | 0.11.3 | не найдена локально (см. crates.io) |
| dirs | 7.0.0 | MIT OR Apache-2.0 |
| dirs-sys | 0.5.0 | MIT OR Apache-2.0 |
| dispatch2 | 0.3.1 | не найдена локально (см. crates.io) |
| displaydoc | 0.2.7 | MIT OR Apache-2.0 |
| dlopen2 | 0.8.2 | не найдена локально (см. crates.io) |
| dlopen2_derive | 0.4.3 | не найдена локально (см. crates.io) |
| dlv-list | 0.5.2 | не найдена локально (см. crates.io) |
| dom_query | 0.28.0 | MIT |
| dom_query | 0.29.0 | не найдена локально (см. crates.io) |
| dpi | 0.1.2 | Apache-2.0 AND MIT |
| dtoa | 1.0.11 | MIT OR Apache-2.0 |
| dtoa-short | 0.3.5 | MPL-2.0 |
| dunce | 1.0.5 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| dyn-clone | 1.0.20 | MIT OR Apache-2.0 |
| ed25519 | 2.2.3 | Apache-2.0 OR MIT |
| ed25519-dalek | 2.2.0 | BSD-3-Clause |
| embed-resource | 3.0.12 | MIT |
| embed_plist | 1.2.2 | не найдена локально (см. crates.io) |
| endi | 1.1.1 | не найдена локально (см. crates.io) |
| enumflags2 | 0.7.12 | не найдена локально (см. crates.io) |
| enumflags2_derive | 0.7.12 | не найдена локально (см. crates.io) |
| equivalent | 1.0.3 | Apache-2.0 OR MIT |
| erased-serde | 0.4.11 | MIT OR Apache-2.0 |
| errno | 0.3.15 | не найдена локально (см. crates.io) |
| event-listener | 5.4.2 | не найдена локально (см. crates.io) |
| event-listener-strategy | 0.5.4 | не найдена локально (см. crates.io) |
| fastrand | 2.5.0 | Apache-2.0 OR MIT |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 |
| fiat-crypto | 0.2.9 | MIT OR Apache-2.0 OR BSD-1-Clause (по crates.io) |
| field-offset | 0.3.6 | не найдена локально (см. crates.io) |
| find-msvc-tools | 0.1.15 | MIT OR Apache-2.0 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 |
| fnv | 1.0.7 | Apache-2.0 / MIT |
| foldhash | 0.2.0 | Zlib |
| foreign-types | 0.3.2 | не найдена локально (см. crates.io) |
| foreign-types | 0.5.0 | не найдена локально (см. crates.io) |
| foreign-types-macros | 0.2.4 | не найдена локально (см. crates.io) |
| foreign-types-shared | 0.1.1 | не найдена локально (см. crates.io) |
| foreign-types-shared | 0.3.1 | не найдена локально (см. crates.io) |
| form_urlencoded | 1.2.2 | MIT OR Apache-2.0 |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 |
| futures-core | 0.3.34 | MIT OR Apache-2.0 |
| futures-executor | 0.3.34 | не найдена локально (см. crates.io) |
| futures-io | 0.3.34 | MIT OR Apache-2.0 |
| futures-lite | 2.6.1 | не найдена локально (см. crates.io) |
| futures-macro | 0.3.34 | MIT OR Apache-2.0 |
| futures-sink | 0.3.34 | MIT OR Apache-2.0 |
| futures-task | 0.3.34 | MIT OR Apache-2.0 |
| futures-util | 0.3.34 | MIT OR Apache-2.0 |
| gdk | 0.18.2 | не найдена локально (см. crates.io) |
| gdk-pixbuf | 0.18.5 | не найдена локально (см. crates.io) |
| gdk-pixbuf-sys | 0.18.0 | не найдена локально (см. crates.io) |
| gdk-sys | 0.18.2 | не найдена локально (см. crates.io) |
| gdkwayland-sys | 0.18.2 | не найдена локально (см. crates.io) |
| gdkx11 | 0.18.2 | не найдена локально (см. crates.io) |
| gdkx11-sys | 0.18.2 | не найдена локально (см. crates.io) |
| generic-array | 0.14.7 | MIT |
| getrandom | 0.2.17 | MIT OR Apache-2.0 |
| getrandom | 0.3.4 | MIT OR Apache-2.0 |
| getrandom | 0.4.3 | MIT OR Apache-2.0 |
| gio | 0.18.4 | не найдена локально (см. crates.io) |
| gio-sys | 0.18.1 | не найдена локально (см. crates.io) |
| glib | 0.18.5 | не найдена локально (см. crates.io) |
| glib-macros | 0.18.5 | не найдена локально (см. crates.io) |
| glib-sys | 0.18.1 | не найдена локально (см. crates.io) |
| glob | 0.3.4 | MIT OR Apache-2.0 |
| gobject-sys | 0.18.0 | не найдена локально (см. crates.io) |
| gtk | 0.18.2 | не найдена локально (см. crates.io) |
| gtk-sys | 0.18.2 | не найдена локально (см. crates.io) |
| gtk3-macros | 0.18.2 | не найдена локально (см. crates.io) |
| hashbrown | 0.12.3 | MIT OR Apache-2.0 |
| hashbrown | 0.14.5 | не найдена локально (см. crates.io) |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 |
| heck | 0.4.1 | не найдена локально (см. crates.io) |
| heck | 0.5.0 | MIT OR Apache-2.0 |
| hermit-abi | 0.5.3 | MIT OR Apache-2.0 (по crates.io) |
| hex | 0.4.3 | MIT OR Apache-2.0 |
| hkdf | 0.13.0 | не найдена локально (см. crates.io) |
| hmac | 0.13.0 | не найдена локально (см. crates.io) |
| html5ever | 0.39.0 | MIT OR Apache-2.0 |
| html5ever | 0.40.1 | не найдена локально (см. crates.io) |
| http | 1.5.0 | MIT OR Apache-2.0 |
| http-body | 1.1.0 | MIT |
| http-body-util | 0.1.5 | MIT |
| httparse | 1.10.1 | MIT OR Apache-2.0 |
| hybrid-array | 0.4.15 | не найдена локально (см. crates.io) |
| hyper | 1.12.0 | MIT |
| hyper-tls | 0.6.0 | MIT/Apache-2.0 |
| hyper-util | 0.1.21 | MIT |
| iana-time-zone | 0.1.65 | не найдена локально (см. crates.io) |
| iana-time-zone-haiku | 0.1.2 | не найдена локально (см. crates.io) |
| ico | 0.6.0 | MIT |
| icu_collections | 2.4.0 | Unicode-3.0 |
| icu_locale_core | 2.4.0 | Unicode-3.0 |
| icu_normalizer | 2.4.0 | Unicode-3.0 |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 |
| icu_properties | 2.4.0 | Unicode-3.0 |
| icu_properties_data | 2.4.0 | Unicode-3.0 |
| icu_provider | 2.4.0 | Unicode-3.0 |
| ident_case | 1.0.1 | MIT/Apache-2.0 |
| idna | 1.1.0 | MIT OR Apache-2.0 |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT |
| indexmap | 1.9.3 | Apache-2.0 OR MIT |
| indexmap | 2.14.2 | Apache-2.0 OR MIT |
| infer | 0.22.0 | MIT |
| inout | 0.1.4 | MIT OR Apache-2.0 |
| inout | 0.2.6 | не найдена локально (см. crates.io) |
| ipnet | 2.12.2 | MIT OR Apache-2.0 |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| javascriptcore-rs | 1.1.2 | не найдена локально (см. crates.io) |
| javascriptcore-rs-sys | 1.1.1 | не найдена локально (см. crates.io) |
| jiff | 0.2.45 | Unlicense OR MIT |
| jiff-core | 0.1.7 | Unlicense OR MIT |
| jiff-static | 0.2.45 | не найдена локально (см. crates.io) |
| jiff-tzdb | 0.1.10 | Unlicense OR MIT |
| jiff-tzdb-platform | 0.1.3 | Unlicense OR MIT |
| jni | 0.21.1 | не найдена локально (см. crates.io) |
| jni-sys | 0.3.1 | не найдена локально (см. crates.io) |
| jni-sys | 0.4.1 | не найдена локально (см. crates.io) |
| jni-sys-macros | 0.4.1 | не найдена локально (см. crates.io) |
| js-sys | 0.3.107 | не найдена локально (см. crates.io) |
| json-patch | 4.2.0 | MIT/Apache-2.0 |
| jsonptr | 0.7.1 | MIT OR Apache-2.0 |
| keyboard-types | 0.8.3 | MIT OR Apache-2.0 |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 |
| libappindicator | 0.9.0 | не найдена локально (см. crates.io) |
| libappindicator-sys | 0.9.0 | не найдена локально (см. crates.io) |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| libdbus-sys | 0.2.7 | не найдена локально (см. crates.io) |
| libloading | 0.7.4 | не найдена локально (см. crates.io) |
| libredox | 0.1.25 | не найдена локально (см. crates.io) |
| link-section | 0.19.4 | не найдена локально (см. crates.io) |
| linux-raw-sys | 0.12.1 | не найдена локально (см. crates.io) |
| litemap | 0.8.3 | Unicode-3.0 |
| lock_api | 0.4.14 | MIT OR Apache-2.0 |
| log | 0.4.35 | MIT OR Apache-2.0 |
| lru-slab | 0.1.3 | MIT OR Apache-2.0 OR Zlib |
| markup5ever | 0.39.0 | MIT OR Apache-2.0 |
| markup5ever | 0.40.0 | не найдена локально (см. crates.io) |
| md5 | 0.8.1 | Apache-2.0 OR MIT |
| memchr | 2.8.3 | Unlicense OR MIT |
| memoffset | 0.9.1 | не найдена локально (см. crates.io) |
| mime | 0.3.18 | MIT OR Apache-2.0 |
| minimal-lexical | 0.2.1 | MIT/Apache-2.0 |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| mio | 1.2.5 | MIT |
| muda | 0.20.0 | Apache-2.0 OR MIT |
| native-tls | 0.2.18 | MIT OR Apache-2.0 |
| ndk | 0.9.0 | не найдена локально (см. crates.io) |
| ndk-context | 0.1.1 | не найдена локально (см. crates.io) |
| ndk-sys | 0.6.0+11769913 | не найдена локально (см. crates.io) |
| new_debug_unreachable | 1.0.6 | MIT |
| nom | 7.1.3 | MIT |
| num | 0.4.3 | не найдена локально (см. crates.io) |
| num-bigint | 0.4.8 | MIT OR Apache-2.0 |
| num-complex | 0.4.6 | не найдена локально (см. crates.io) |
| num-conv | 0.2.2 | MIT OR Apache-2.0 |
| num-integer | 0.1.47 | MIT OR Apache-2.0 |
| num-iter | 0.1.46 | не найдена локально (см. crates.io) |
| num-rational | 0.4.2 | не найдена локально (см. crates.io) |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| num_enum | 0.7.6 | не найдена локально (см. crates.io) |
| num_enum_derive | 0.7.6 | не найдена локально (см. crates.io) |
| objc2 | 0.6.5 | не найдена локально (см. crates.io) |
| objc2-app-kit | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-cloud-kit | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-data | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-foundation | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-graphics | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-image | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-location | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-text | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-encode | 4.1.0 | не найдена локально (см. crates.io) |
| objc2-exception-helper | 0.1.1 | не найдена локально (см. crates.io) |
| objc2-foundation | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-io-surface | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-quartz-core | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-ui-kit | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-user-notifications | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-web-kit | 0.3.2 | не найдена локально (см. crates.io) |
| oid-registry | 0.8.1 | MIT OR Apache-2.0 |
| once_cell | 1.21.4 | MIT OR Apache-2.0 |
| opaque-debug | 0.3.1 | MIT OR Apache-2.0 |
| openssl | 0.10.82 | не найдена локально (см. crates.io) |
| openssl-macros | 0.1.1 | не найдена локально (см. crates.io) |
| openssl-probe | 0.2.2 | не найдена локально (см. crates.io) |
| openssl-sys | 0.9.118 | не найдена локально (см. crates.io) |
| option-ext | 0.2.0 | MPL-2.0 |
| ordered-multimap | 0.7.3 | не найдена локально (см. crates.io) |
| ordered-stream | 0.2.0 | не найдена локально (см. crates.io) |
| pango | 0.18.3 | не найдена локально (см. crates.io) |
| pango-sys | 0.18.0 | не найдена локально (см. crates.io) |
| parking | 2.2.1 | не найдена локально (см. crates.io) |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |
| phf | 0.13.1 | MIT |
| phf | 0.14.0 | не найдена локально (см. crates.io) |
| phf_codegen | 0.13.1 | MIT |
| phf_codegen | 0.14.0 | не найдена локально (см. crates.io) |
| phf_generator | 0.13.1 | MIT |
| phf_generator | 0.14.0 | не найдена локально (см. crates.io) |
| phf_macros | 0.13.1 | MIT |
| phf_macros | 0.14.0 | не найдена локально (см. crates.io) |
| phf_shared | 0.13.1 | MIT |
| phf_shared | 0.14.0 | не найдена локально (см. crates.io) |
| pin-project-lite | 0.2.17 | Apache-2.0 OR MIT |
| piper | 0.2.5 | не найдена локально (см. crates.io) |
| pkcs8 | 0.10.2 | Apache-2.0 OR MIT |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 |
| plist | 1.10.3 | MIT |
| png | 0.18.1 | MIT OR Apache-2.0 |
| polling | 3.11.0 | не найдена локально (см. crates.io) |
| poly1305 | 0.8.0 | Apache-2.0 OR MIT |
| portable-atomic | 1.15.0 | не найдена локально (см. crates.io) |
| portable-atomic-util | 0.2.8 | не найдена локально (см. crates.io) |
| potential_utf | 0.1.6 | Unicode-3.0 |
| powerfmt | 0.2.1 | MIT OR Apache-2.0 |
| precomputed-hash | 0.1.1 | MIT |
| proc-macro-crate | 1.3.1 | не найдена локально (см. crates.io) |
| proc-macro-crate | 2.0.2 | не найдена локально (см. crates.io) |
| proc-macro-crate | 3.5.0 | не найдена локально (см. crates.io) |
| proc-macro-error | 1.0.4 | не найдена локально (см. crates.io) |
| proc-macro-error-attr | 1.0.4 | не найдена локально (см. crates.io) |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quick-xml | 0.42.0 | MIT |
| quinn | 0.11.12 | MIT OR Apache-2.0 |
| quinn-proto | 0.11.19 | MIT OR Apache-2.0 |
| quinn-udp | 0.5.16 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| r-efi | 5.3.0 | не найдена локально (см. crates.io) |
| r-efi | 6.0.0 | не найдена локально (см. crates.io) |
| rand | 0.10.4 | MIT OR Apache-2.0 |
| rand_core | 0.6.4 | MIT OR Apache-2.0 |
| rand_core | 0.10.1 | MIT OR Apache-2.0 |
| rand_pcg | 0.10.3 | MIT OR Apache-2.0 |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| rcgen | 0.14.11 | MIT OR Apache-2.0 |
| redox_syscall | 0.5.18 | не найдена локально (см. crates.io) |
| redox_users | 0.5.3 | не найдена локально (см. crates.io) |
| ref-cast | 1.0.27 | MIT OR Apache-2.0 |
| ref-cast-impl | 1.0.27 | MIT OR Apache-2.0 |
| regex | 1.13.1 | MIT OR Apache-2.0 |
| regex-automata | 0.4.18 | MIT OR Apache-2.0 |
| regex-syntax | 0.8.11 | MIT OR Apache-2.0 |
| reqwest | 0.13.5 | MIT OR Apache-2.0 |
| ring | 0.17.14 | Apache-2.0 AND ISC |
| rust-ini | 0.21.3 | не найдена локально (см. crates.io) |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT |
| rustc_version | 0.4.1 | MIT OR Apache-2.0 |
| rusticata-macros | 4.1.0 | MIT/Apache-2.0 |
| rustix | 1.1.6 | не найдена локально (см. crates.io) |
| rustls | 0.23.48 | Apache-2.0 OR ISC OR MIT |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 |
| rustls-webpki | 0.103.17 | ISC |
| rustversion | 1.0.23 | не найдена локально (см. crates.io) |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 |
| same-file | 1.0.6 | Unlicense/MIT |
| schannel | 0.1.30 | MIT |
| schemars | 0.8.22 | MIT |
| schemars | 0.9.0 | MIT |
| schemars | 1.2.3 | MIT |
| schemars_derive | 0.8.22 | MIT |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 |
| secret-service | 5.2.0 | не найдена локально (см. crates.io) |
| security-framework | 3.7.0 | не найдена локально (см. crates.io) |
| security-framework-sys | 2.17.0 | не найдена локально (см. crates.io) |
| selectors | 0.38.0 | MPL-2.0 |
| selectors | 0.41.0 | не найдена локально (см. crates.io) |
| semver | 1.0.28 | MIT OR Apache-2.0 |
| serde | 1.0.229 | MIT OR Apache-2.0 |
| serde-untagged | 0.1.9 | MIT OR Apache-2.0 |
| serde_core | 1.0.229 | MIT OR Apache-2.0 |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 |
| serde_derive_internals | 0.29.1 | MIT OR Apache-2.0 |
| serde_json | 1.0.154 | MIT OR Apache-2.0 |
| serde_repr | 0.1.21 | MIT OR Apache-2.0 |
| serde_spanned | 0.6.9 | не найдена локально (см. crates.io) |
| serde_spanned | 1.1.3 | MIT OR Apache-2.0 |
| serde_urlencoded | 0.7.1 | MIT/Apache-2.0 |
| serde_with | 3.24.0 | MIT OR Apache-2.0 |
| serde_with_macros | 3.24.0 | MIT OR Apache-2.0 |
| serialize-to-javascript | 0.1.2 | MIT OR Apache-2.0 |
| serialize-to-javascript-impl | 0.1.2 | MIT OR Apache-2.0 |
| servo_arc | 0.4.3 | MIT OR Apache-2.0 |
| servo_arc | 0.5.0 | не найдена локально (см. crates.io) |
| sha1 | 0.10.7 | MIT OR Apache-2.0 |
| sha2 | 0.10.9 | MIT OR Apache-2.0 |
| sha2 | 0.11.1 | не найдена локально (см. crates.io) |
| shlex | 2.0.1 | MIT OR Apache-2.0 |
| signal-hook-registry | 1.4.8 | не найдена локально (см. crates.io) |
| signature | 2.2.0 | Apache-2.0 OR MIT |
| simd-adler32 | 0.3.10 | MIT |
| siphasher | 1.0.4 | MIT OR Apache-2.0 |
| slab | 0.4.12 | MIT |
| smallvec | 1.16.5 | MIT OR Apache-2.0 |
| socket2 | 0.6.5 | MIT OR Apache-2.0 |
| softbuffer | 0.4.8 | MIT OR Apache-2.0 |
| soup3 | 0.5.0 | не найдена локально (см. crates.io) |
| soup3-sys | 0.5.0 | не найдена локально (см. crates.io) |
| spki | 0.7.3 | Apache-2.0 OR MIT |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 |
| static_vcruntime | 3.0.0 | MIT OR Apache-2.0 OR Zlib |
| string_cache | 0.9.0 | MIT OR Apache-2.0 |
| string_cache | 0.11.0 | не найдена локально (см. crates.io) |
| string_cache_codegen | 0.6.1 | MIT OR Apache-2.0 |
| string_cache_codegen | 0.11.2 | не найдена локально (см. crates.io) |
| strsim | 0.11.1 | MIT |
| subtle | 2.6.1 | BSD-3-Clause |
| swift-rs | 1.0.9 | не найдена локально (см. crates.io) |
| syn | 1.0.109 | не найдена локально (см. crates.io) |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| sync_wrapper | 1.0.2 | Apache-2.0 |
| synstructure | 0.13.2 | MIT |
| synstructure | 0.14.0 | MIT |
| system-deps | 6.2.2 | не найдена локально (см. crates.io) |
| tao | 0.37.2 | Apache-2.0 |
| tao-macros | 0.1.4 | не найдена локально (см. crates.io) |
| target-lexicon | 0.12.16 | не найдена локально (см. crates.io) |
| tauri | 2.12.5 | Apache-2.0 OR MIT |
| tauri-build | 2.7.4 | Apache-2.0 OR MIT |
| tauri-codegen | 2.7.4 | Apache-2.0 OR MIT |
| tauri-macros | 2.7.4 | Apache-2.0 OR MIT |
| tauri-plugin | 2.7.4 | Apache-2.0 OR MIT |
| tauri-plugin-deep-link | 2.6.3 | Apache-2.0 OR MIT |
| tauri-plugin-single-instance | 2.5.5 | Apache-2.0 OR MIT |
| tauri-runtime | 2.12.2 | Apache-2.0 OR MIT |
| tauri-runtime-wry | 2.12.3 | Apache-2.0 OR MIT |
| tauri-utils | 2.10.4 | Apache-2.0 OR MIT |
| tauri-winres | 0.3.7 | MIT |
| tempfile | 3.27.0 | MIT OR Apache-2.0 |
| tendril | 0.5.1 | MIT OR Apache-2.0 |
| thiserror | 1.0.69 | не найдена локально (см. crates.io) |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| thiserror-impl | 1.0.69 | не найдена локально (см. crates.io) |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| time | 0.3.55 | MIT OR Apache-2.0 |
| time-core | 0.1.9 | MIT OR Apache-2.0 |
| time-macros | 0.2.32 | MIT OR Apache-2.0 |
| tiny-keccak | 2.0.2 | не найдена локально (см. crates.io) |
| tinystr | 0.8.5 | Unicode-3.0 |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| tokio | 1.54.1 | MIT |
| tokio-macros | 2.7.2 | MIT |
| tokio-native-tls | 0.3.1 | MIT |
| tokio-util | 0.7.20 | MIT |
| toml | 0.8.2 | не найдена локально (см. crates.io) |
| toml | 0.9.12+spec-1.1.0 | MIT OR Apache-2.0 |
| toml | 1.2.1+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_datetime | 0.6.3 | не найдена локально (см. crates.io) |
| toml_datetime | 0.7.5+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_edit | 0.19.15 | не найдена локально (см. crates.io) |
| toml_edit | 0.20.2 | не найдена локально (см. crates.io) |
| toml_edit | 0.25.19+spec-1.1.0 | не найдена локально (см. crates.io) |
| toml_parser | 1.1.5+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 |
| tower | 0.5.3 | MIT |
| tower-http | 0.6.11 | MIT |
| tower-layer | 0.3.3 | MIT |
| tower-service | 0.3.3 | MIT |
| tracing | 0.1.44 | MIT |
| tracing-attributes | 0.1.31 | MIT |
| tracing-core | 0.1.36 | MIT |
| tray-icon | 0.25.1 | MIT OR Apache-2.0 |
| try-lock | 0.2.5 | MIT |
| typeid | 1.0.3 | MIT OR Apache-2.0 |
| typenum | 1.20.1 | MIT OR Apache-2.0 |
| uds_windows | 1.2.1 | не найдена локально (см. crates.io) |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 |
| universal-hash | 0.5.1 | MIT OR Apache-2.0 |
| untrusted | 0.9.0 | ISC |
| url | 2.5.8 | MIT OR Apache-2.0 |
| urlpattern | 0.6.0 | MIT |
| utf8_iter | 1.1.0 | Apache-2.0 OR MIT |
| utf_types | 1.0.0 | Apache-2.0 OR MIT |
| uuid | 1.29.2 | Apache-2.0 OR MIT |
| vcpkg | 0.2.15 | не найдена локально (см. crates.io) |
| version-compare | 0.2.1 | не найдена локально (см. crates.io) |
| version_check | 0.9.5 | MIT/Apache-2.0 |
| vswhom | 0.1.0 | MIT |
| vswhom-sys | 0.1.3 | MIT |
| walkdir | 2.5.0 | Unlicense/MIT |
| want | 0.3.2 | MIT |
| wasi | 0.11.1+wasi-snapshot-preview1 | не найдена локально (см. crates.io) |
| wasip2 | 1.0.4+wasi-0.2.12 | не найдена локально (см. crates.io) |
| wasm-bindgen | 0.2.130 | не найдена локально (см. crates.io) |
| wasm-bindgen-futures | 0.4.80 | не найдена локально (см. crates.io) |
| wasm-bindgen-macro | 0.2.130 | не найдена локально (см. crates.io) |
| wasm-bindgen-macro-support | 0.2.130 | не найдена локально (см. crates.io) |
| wasm-bindgen-shared | 0.2.130 | не найдена локально (см. crates.io) |
| wasm-streams | 0.5.0 | не найдена локально (см. crates.io) |
| web-sys | 0.3.107 | не найдена локально (см. crates.io) |
| web-time | 1.1.0 | MIT OR Apache-2.0 |
| web_atoms | 0.2.6 | MIT OR Apache-2.0 |
| web_atoms | 0.3.0 | не найдена локально (см. crates.io) |
| webkit2gtk | 2.0.2 | не найдена локально (см. crates.io) |
| webkit2gtk-sys | 2.0.2 | не найдена локально (см. crates.io) |
| webview2-com | 0.39.1 | MIT |
| webview2-com-macros | 0.8.1 | MIT |
| webview2-com-sys | 0.39.1 | MIT |
| winapi | 0.3.9 | не найдена локально (см. crates.io) |
| winapi-i686-pc-windows-gnu | 0.4.0 | не найдена локально (см. crates.io) |
| winapi-util | 0.1.11 | Unlicense OR MIT |
| winapi-x86_64-pc-windows-gnu | 0.4.0 | не найдена локально (см. crates.io) |
| window-vibrancy | 0.8.1 | Apache-2.0 OR MIT |
| windows | 0.62.2 | MIT OR Apache-2.0 |
| windows-collections | 0.3.2 | MIT OR Apache-2.0 |
| windows-core | 0.62.2 | MIT OR Apache-2.0 |
| windows-future | 0.3.2 | MIT OR Apache-2.0 |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-numerics | 0.3.1 | MIT OR Apache-2.0 |
| windows-registry | 0.6.1 | MIT OR Apache-2.0 |
| windows-result | 0.4.1 | MIT OR Apache-2.0 |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 |
| windows-sys | 0.45.0 | не найдена локально (см. crates.io) |
| windows-sys | 0.52.0 | не найдена локально (см. crates.io) |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| windows-targets | 0.42.2 | не найдена локально (см. crates.io) |
| windows-targets | 0.52.6 | не найдена локально (см. crates.io) |
| windows-threading | 0.2.1 | MIT OR Apache-2.0 |
| windows-version | 0.1.7 | MIT OR Apache-2.0 |
| windows_aarch64_gnullvm | 0.42.2 | не найдена локально (см. crates.io) |
| windows_aarch64_gnullvm | 0.52.6 | не найдена локально (см. crates.io) |
| windows_aarch64_msvc | 0.42.2 | не найдена локально (см. crates.io) |
| windows_aarch64_msvc | 0.52.6 | не найдена локально (см. crates.io) |
| windows_i686_gnu | 0.42.2 | не найдена локально (см. crates.io) |
| windows_i686_gnu | 0.52.6 | не найдена локально (см. crates.io) |
| windows_i686_gnullvm | 0.52.6 | не найдена локально (см. crates.io) |
| windows_i686_msvc | 0.42.2 | не найдена локально (см. crates.io) |
| windows_i686_msvc | 0.52.6 | не найдена локально (см. crates.io) |
| windows_x86_64_gnu | 0.42.2 | не найдена локально (см. crates.io) |
| windows_x86_64_gnu | 0.52.6 | не найдена локально (см. crates.io) |
| windows_x86_64_gnullvm | 0.42.2 | не найдена локально (см. crates.io) |
| windows_x86_64_gnullvm | 0.52.6 | не найдена локально (см. crates.io) |
| windows_x86_64_msvc | 0.42.2 | не найдена локально (см. crates.io) |
| windows_x86_64_msvc | 0.52.6 | не найдена локально (см. crates.io) |
| winnow | 0.5.40 | не найдена локально (см. crates.io) |
| winnow | 0.7.15 | MIT |
| winnow | 1.0.5 | MIT |
| winreg | 0.56.0 | MIT |
| wit-bindgen | 0.57.1 | не найдена локально (см. crates.io) |
| writeable | 0.6.4 | Unicode-3.0 |
| wry | 0.57.2 | Apache-2.0 OR MIT |
| x11 | 2.21.0 | не найдена локально (см. crates.io) |
| x11-dl | 2.21.0 | не найдена локально (см. crates.io) |
| x509-parser | 0.18.1 | MIT OR Apache-2.0 |
| yasna | 0.6.0 | MIT OR Apache-2.0 |
| yoke | 0.8.4 | Unicode-3.0 |
| yoke-derive | 0.8.4 | Unicode-3.0 |
| zbus | 5.19.0 | не найдена локально (см. crates.io) |
| zbus_macros | 5.19.0 | не найдена локально (см. crates.io) |
| zbus_names | 4.3.5 | не найдена локально (см. crates.io) |
| zcheapstr | 1.2.0 | не найдена локально (см. crates.io) |
| zerofrom | 0.1.8 | Unicode-3.0 |
| zerofrom-derive | 0.1.8 | Unicode-3.0 |
| zeroize | 1.9.1 | Apache-2.0 OR MIT |
| zerotrie | 0.2.5 | Unicode-3.0 |
| zerovec | 0.11.9 | Unicode-3.0 |
| zerovec-derive | 0.11.7 | Unicode-3.0 |
| zip | 6.0.0 | MIT |
| zlib-rs | 0.6.8 | Zlib |
| zmij | 1.0.23 | MIT |
| zvariant | 5.15.1 | не найдена локально (см. crates.io) |
| zvariant_derive | 5.15.1 | не найдена локально (см. crates.io) |
| zvariant_utils | 4.2.0 | не найдена локально (см. crates.io) |

## Установщик (Rust)

Пакеты из `installer/Cargo.lock`.

| Крейт | Версия | Лицензия |
|---|---|---|
| atk | 0.18.2 | не найдена локально (см. crates.io) |
| atk-sys | 0.18.2 | не найдена локально (см. crates.io) |
| autocfg | 1.5.1 | Apache-2.0 OR MIT |
| base64 | 0.23.1 | MIT OR Apache-2.0 |
| bit-set | 0.11.1 | не найдена локально (см. crates.io) |
| bit-vec | 0.10.2 | не найдена локально (см. crates.io) |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |
| block2 | 0.6.2 | не найдена локально (см. crates.io) |
| bumpalo | 3.20.4 | не найдена локально (см. crates.io) |
| bytes | 1.12.2 | MIT |
| cairo-rs | 0.18.5 | не найдена локально (см. crates.io) |
| cairo-sys-rs | 0.18.2 | не найдена локально (см. crates.io) |
| cc | 1.11.2 | MIT OR Apache-2.0 |
| cesu8 | 1.1.0 | не найдена локально (см. crates.io) |
| cfg-expr | 0.15.8 | не найдена локально (см. crates.io) |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| combine | 4.6.9 | не найдена локально (см. crates.io) |
| cookie | 0.18.2 | MIT OR Apache-2.0 |
| core-foundation | 0.10.1 | не найдена локально (см. crates.io) |
| core-foundation-sys | 0.8.7 | не найдена локально (см. crates.io) |
| core-graphics | 0.25.0 | не найдена локально (см. crates.io) |
| core-graphics-types | 0.2.0 | не найдена локально (см. crates.io) |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |
| crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |
| cssparser | 0.38.0 | не найдена локально (см. crates.io) |
| cssparser-macros | 0.7.1 | MPL-2.0 |
| dbus | 0.9.12 | не найдена локально (см. crates.io) |
| deranged | 0.5.9 | MIT OR Apache-2.0 |
| derive_more | 2.1.1 | MIT |
| derive_more-impl | 2.1.1 | MIT |
| digest | 0.10.7 | MIT OR Apache-2.0 |
| dirs | 7.0.0 | MIT OR Apache-2.0 |
| dirs-sys | 0.5.0 | MIT OR Apache-2.0 |
| dispatch2 | 0.3.1 | не найдена локально (см. crates.io) |
| displaydoc | 0.2.7 | MIT OR Apache-2.0 |
| dlopen2 | 0.8.2 | не найдена локально (см. crates.io) |
| dlopen2_derive | 0.4.3 | не найдена локально (см. crates.io) |
| dom_query | 0.29.0 | не найдена локально (см. crates.io) |
| dpi | 0.1.2 | Apache-2.0 AND MIT |
| dtoa | 1.0.11 | MIT OR Apache-2.0 |
| dtoa-short | 0.3.5 | MPL-2.0 |
| dunce | 1.0.5 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| embed-resource | 3.0.12 | MIT |
| equivalent | 1.0.3 | Apache-2.0 OR MIT |
| errno | 0.3.15 | не найдена локально (см. crates.io) |
| fastrand | 2.5.0 | Apache-2.0 OR MIT |
| field-offset | 0.3.6 | не найдена локально (см. crates.io) |
| find-msvc-tools | 0.1.15 | MIT OR Apache-2.0 |
| foldhash | 0.2.0 | Zlib |
| foreign-types | 0.5.0 | не найдена локально (см. crates.io) |
| foreign-types-macros | 0.2.4 | не найдена локально (см. crates.io) |
| foreign-types-shared | 0.3.1 | не найдена локально (см. crates.io) |
| form_urlencoded | 1.2.2 | MIT OR Apache-2.0 |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 |
| futures-core | 0.3.34 | MIT OR Apache-2.0 |
| futures-executor | 0.3.34 | не найдена локально (см. crates.io) |
| futures-io | 0.3.34 | MIT OR Apache-2.0 |
| futures-macro | 0.3.34 | MIT OR Apache-2.0 |
| futures-task | 0.3.34 | MIT OR Apache-2.0 |
| futures-util | 0.3.34 | MIT OR Apache-2.0 |
| gdk | 0.18.2 | не найдена локально (см. crates.io) |
| gdk-pixbuf | 0.18.5 | не найдена локально (см. crates.io) |
| gdk-pixbuf-sys | 0.18.0 | не найдена локально (см. crates.io) |
| gdk-sys | 0.18.2 | не найдена локально (см. crates.io) |
| gdkwayland-sys | 0.18.2 | не найдена локально (см. crates.io) |
| gdkx11-sys | 0.18.2 | не найдена локально (см. crates.io) |
| generic-array | 0.14.7 | MIT |
| getrandom | 0.4.3 | MIT OR Apache-2.0 |
| gio | 0.18.4 | не найдена локально (см. crates.io) |
| gio-sys | 0.18.1 | не найдена локально (см. crates.io) |
| glib | 0.18.5 | не найдена локально (см. crates.io) |
| glib-macros | 0.18.5 | не найдена локально (см. crates.io) |
| glib-sys | 0.18.1 | не найдена локально (см. crates.io) |
| gobject-sys | 0.18.0 | не найдена локально (см. crates.io) |
| gtk | 0.18.2 | не найдена локально (см. crates.io) |
| gtk-sys | 0.18.2 | не найдена локально (см. crates.io) |
| gtk3-macros | 0.18.2 | не найдена локально (см. crates.io) |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 |
| heck | 0.4.1 | не найдена локально (см. crates.io) |
| heck | 0.5.0 | MIT OR Apache-2.0 |
| html5ever | 0.40.1 | не найдена локально (см. crates.io) |
| http | 1.5.0 | MIT OR Apache-2.0 |
| icu_collections | 2.4.0 | Unicode-3.0 |
| icu_locale_core | 2.4.0 | Unicode-3.0 |
| icu_normalizer | 2.4.0 | Unicode-3.0 |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 |
| icu_properties | 2.4.0 | Unicode-3.0 |
| icu_properties_data | 2.4.0 | Unicode-3.0 |
| icu_provider | 2.4.0 | Unicode-3.0 |
| idna | 1.1.0 | MIT OR Apache-2.0 |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT |
| indexmap | 2.14.2 | Apache-2.0 OR MIT |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| jni | 0.21.1 | не найдена локально (см. crates.io) |
| jni-sys | 0.3.1 | не найдена локально (см. crates.io) |
| jni-sys | 0.4.1 | не найдена локально (см. crates.io) |
| jni-sys-macros | 0.4.1 | не найдена локально (см. crates.io) |
| jobserver | 0.1.35 | MIT OR Apache-2.0 |
| js-sys | 0.3.107 | не найдена локально (см. crates.io) |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| libdbus-sys | 0.2.7 | не найдена локально (см. crates.io) |
| libredox | 0.1.25 | не найдена локально (см. crates.io) |
| linux-raw-sys | 0.12.1 | не найдена локально (см. crates.io) |
| litemap | 0.8.3 | Unicode-3.0 |
| lock_api | 0.4.14 | MIT OR Apache-2.0 |
| log | 0.4.35 | MIT OR Apache-2.0 |
| markup5ever | 0.40.0 | не найдена локально (см. crates.io) |
| memchr | 2.8.3 | Unlicense OR MIT |
| memoffset | 0.9.1 | не найдена локально (см. crates.io) |
| ndk | 0.9.0 | не найдена локально (см. crates.io) |
| ndk-context | 0.1.1 | не найдена локально (см. crates.io) |
| ndk-sys | 0.6.0+11769913 | не найдена локально (см. crates.io) |
| new_debug_unreachable | 1.0.6 | MIT |
| num-conv | 0.2.2 | MIT OR Apache-2.0 |
| num_enum | 0.7.6 | не найдена локально (см. crates.io) |
| num_enum_derive | 0.7.6 | не найдена локально (см. crates.io) |
| objc2 | 0.6.5 | не найдена локально (см. crates.io) |
| objc2-app-kit | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-cloud-kit | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-data | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-foundation | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-graphics | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-image | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-location | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-core-text | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-encode | 4.1.0 | не найдена локально (см. crates.io) |
| objc2-exception-helper | 0.1.1 | не найдена локально (см. crates.io) |
| objc2-foundation | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-io-surface | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-quartz-core | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-ui-kit | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-user-notifications | 0.3.2 | не найдена локально (см. crates.io) |
| objc2-web-kit | 0.3.2 | не найдена локально (см. crates.io) |
| once_cell | 1.21.4 | MIT OR Apache-2.0 |
| option-ext | 0.2.0 | MPL-2.0 |
| pango | 0.18.3 | не найдена локально (см. crates.io) |
| pango-sys | 0.18.0 | не найдена локально (см. crates.io) |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |
| phf | 0.14.0 | не найдена локально (см. crates.io) |
| phf_codegen | 0.14.0 | не найдена локально (см. crates.io) |
| phf_generator | 0.14.0 | не найдена локально (см. crates.io) |
| phf_macros | 0.14.0 | не найдена локально (см. crates.io) |
| phf_shared | 0.14.0 | не найдена локально (см. crates.io) |
| pin-project-lite | 0.2.17 | Apache-2.0 OR MIT |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 |
| potential_utf | 0.1.6 | Unicode-3.0 |
| powerfmt | 0.2.1 | MIT OR Apache-2.0 |
| precomputed-hash | 0.1.1 | MIT |
| proc-macro-crate | 1.3.1 | не найдена локально (см. crates.io) |
| proc-macro-crate | 2.0.2 | не найдена локально (см. crates.io) |
| proc-macro-crate | 3.5.0 | не найдена локально (см. crates.io) |
| proc-macro-error | 1.0.4 | не найдена локально (см. crates.io) |
| proc-macro-error-attr | 1.0.4 | не найдена локально (см. crates.io) |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| r-efi | 6.0.0 | не найдена локально (см. crates.io) |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| redox_syscall | 0.5.18 | не найдена локально (см. crates.io) |
| redox_users | 0.5.3 | не найдена локально (см. crates.io) |
| rfd | 0.16.1 | MIT |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT |
| rustc_version | 0.4.1 | MIT OR Apache-2.0 |
| rustix | 1.1.6 | не найдена локально (см. crates.io) |
| rustversion | 1.0.23 | не найдена локально (см. crates.io) |
| ruzstd | 0.8.3 | MIT |
| same-file | 1.0.6 | Unlicense/MIT |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 |
| selectors | 0.41.0 | не найдена локально (см. crates.io) |
| semver | 1.0.28 | MIT OR Apache-2.0 |
| serde | 1.0.229 | MIT OR Apache-2.0 |
| serde_core | 1.0.229 | MIT OR Apache-2.0 |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 |
| serde_json | 1.0.154 | MIT OR Apache-2.0 |
| serde_spanned | 0.6.9 | не найдена локально (см. crates.io) |
| serde_spanned | 1.1.3 | MIT OR Apache-2.0 |
| servo_arc | 0.5.0 | не найдена локально (см. crates.io) |
| sha2 | 0.10.9 | MIT OR Apache-2.0 |
| shlex | 2.0.1 | MIT OR Apache-2.0 |
| siphasher | 1.0.4 | MIT OR Apache-2.0 |
| slab | 0.4.12 | MIT |
| smallvec | 1.16.6 | MIT OR Apache-2.0 |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 |
| string_cache | 0.11.0 | не найдена локально (см. crates.io) |
| string_cache_codegen | 0.11.2 | не найдена локально (см. crates.io) |
| syn | 1.0.109 | не найдена локально (см. crates.io) |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| synstructure | 0.14.0 | MIT |
| system-deps | 6.2.2 | не найдена локально (см. crates.io) |
| tao | 0.37.2 | Apache-2.0 |
| tao-macros | 0.1.4 | не найдена локально (см. crates.io) |
| target-lexicon | 0.12.16 | не найдена локально (см. crates.io) |
| tempfile | 3.27.0 | MIT OR Apache-2.0 |
| tendril | 0.5.1 | MIT OR Apache-2.0 |
| thiserror | 1.0.69 | не найдена локально (см. crates.io) |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| thiserror-impl | 1.0.69 | не найдена локально (см. crates.io) |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| time | 0.3.55 | MIT OR Apache-2.0 |
| time-core | 0.1.9 | MIT OR Apache-2.0 |
| time-macros | 0.2.32 | MIT OR Apache-2.0 |
| tinystr | 0.8.5 | Unicode-3.0 |
| tokio | 1.54.1 | MIT |
| toml | 0.8.2 | не найдена локально (см. crates.io) |
| toml | 1.2.1+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_datetime | 0.6.3 | не найдена локально (см. crates.io) |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_edit | 0.19.15 | не найдена локально (см. crates.io) |
| toml_edit | 0.20.2 | не найдена локально (см. crates.io) |
| toml_edit | 0.25.19+spec-1.1.0 | не найдена локально (см. crates.io) |
| toml_parser | 1.1.5+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 |
| twox-hash | 2.1.5 | MIT |
| typenum | 1.20.1 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 |
| url | 2.5.8 | MIT OR Apache-2.0 |
| utf8_iter | 1.1.0 | Apache-2.0 OR MIT |
| utf_types | 1.0.0 | Apache-2.0 OR MIT |
| version-compare | 0.2.1 | не найдена локально (см. crates.io) |
| version_check | 0.9.5 | MIT/Apache-2.0 |
| vswhom | 0.1.0 | MIT |
| vswhom-sys | 0.1.3 | MIT |
| walkdir | 2.5.0 | Unlicense/MIT |
| wasm-bindgen | 0.2.130 | не найдена локально (см. crates.io) |
| wasm-bindgen-futures | 0.4.80 | не найдена локально (см. crates.io) |
| wasm-bindgen-macro | 0.2.130 | не найдена локально (см. crates.io) |
| wasm-bindgen-macro-support | 0.2.130 | не найдена локально (см. crates.io) |
| wasm-bindgen-shared | 0.2.130 | не найдена локально (см. crates.io) |
| web-sys | 0.3.107 | не найдена локально (см. crates.io) |
| web_atoms | 0.3.0 | не найдена локально (см. crates.io) |
| webview2-com | 0.39.1 | MIT |
| webview2-com-macros | 0.8.1 | MIT |
| webview2-com-sys | 0.39.1 | MIT |
| winapi | 0.3.9 | не найдена локально (см. crates.io) |
| winapi-i686-pc-windows-gnu | 0.4.0 | не найдена локально (см. crates.io) |
| winapi-util | 0.1.11 | Unlicense OR MIT |
| winapi-x86_64-pc-windows-gnu | 0.4.0 | не найдена локально (см. crates.io) |
| windows | 0.62.2 | MIT OR Apache-2.0 |
| windows-collections | 0.3.2 | MIT OR Apache-2.0 |
| windows-core | 0.62.2 | MIT OR Apache-2.0 |
| windows-future | 0.3.2 | MIT OR Apache-2.0 |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-numerics | 0.3.1 | MIT OR Apache-2.0 |
| windows-result | 0.4.1 | MIT OR Apache-2.0 |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 |
| windows-sys | 0.45.0 | не найдена локально (см. crates.io) |
| windows-sys | 0.60.2 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| windows-targets | 0.42.2 | не найдена локально (см. crates.io) |
| windows-targets | 0.53.5 | MIT OR Apache-2.0 |
| windows-threading | 0.2.1 | MIT OR Apache-2.0 |
| windows-version | 0.1.7 | MIT OR Apache-2.0 |
| windows_aarch64_gnullvm | 0.42.2 | не найдена локально (см. crates.io) |
| windows_aarch64_gnullvm | 0.53.1 | не найдена локально (см. crates.io) |
| windows_aarch64_msvc | 0.42.2 | не найдена локально (см. crates.io) |
| windows_aarch64_msvc | 0.53.1 | не найдена локально (см. crates.io) |
| windows_i686_gnu | 0.42.2 | не найдена локально (см. crates.io) |
| windows_i686_gnu | 0.53.1 | не найдена локально (см. crates.io) |
| windows_i686_gnullvm | 0.53.1 | не найдена локально (см. crates.io) |
| windows_i686_msvc | 0.42.2 | не найдена локально (см. crates.io) |
| windows_i686_msvc | 0.53.1 | не найдена локально (см. crates.io) |
| windows_x86_64_gnu | 0.42.2 | не найдена локально (см. crates.io) |
| windows_x86_64_gnu | 0.53.1 | не найдена локально (см. crates.io) |
| windows_x86_64_gnullvm | 0.42.2 | не найдена локально (см. crates.io) |
| windows_x86_64_gnullvm | 0.53.1 | не найдена локально (см. crates.io) |
| windows_x86_64_msvc | 0.42.2 | не найдена локально (см. crates.io) |
| windows_x86_64_msvc | 0.53.1 | MIT OR Apache-2.0 |
| winnow | 0.5.40 | не найдена локально (см. crates.io) |
| winnow | 1.0.5 | MIT |
| winreg | 0.56.0 | MIT |
| writeable | 0.6.4 | Unicode-3.0 |
| wry | 0.57.3 | Apache-2.0 OR MIT |
| x11 | 2.21.0 | не найдена локально (см. crates.io) |
| x11-dl | 2.21.0 | не найдена локально (см. crates.io) |
| yoke | 0.8.4 | Unicode-3.0 |
| yoke-derive | 0.8.4 | Unicode-3.0 |
| zerofrom | 0.1.8 | Unicode-3.0 |
| zerofrom-derive | 0.1.8 | Unicode-3.0 |
| zerotrie | 0.2.5 | Unicode-3.0 |
| zerovec | 0.11.9 | Unicode-3.0 |
| zerovec-derive | 0.11.7 | Unicode-3.0 |
| zmij | 1.0.23 | MIT |
| zstd | 0.13.5 | BSD-3-Clause |
| zstd-safe | 7.4.1 | BSD-3-Clause |
| zstd-sys | 2.1.3+zstd.1.5.7 | BSD-3-Clause AND BSD-2-Clause |
