# Книги FTB Quests для тестов Студии (модуль «Квесты»)

Короткие выдержки из настоящих книг сборок каталога — только для `cargo test` (`src/studio_quests/tests.rs`):

| Папка | Сборка | FTB Quests | Формат |
|---|---|---|---|
| `atm9-1.20` | All the Mods 9 (1.20.1) | 2001.x | SNBT, тексты в главах, ключи `{atm9.…}` |
| `atm10-1.21` | All the Mods 10 (1.21.1) | 2101.x | SNBT + `lang/<язык>/chapters/*.snbt` |
| `atm11-26` | All the Mods 11 (26.1) | 26.x | JSON5 + `lang/` |
| `ob-1.16` | FTB OceanBlock (1.16.5) | 1605.x | SNBT, тексты в главах, предметы строкой |
| `sb2-1.12` | FTB StoneBlock 2 (1.12.2) | 1.12 | папка на главу, файл на квест — только чтение |

Источники: репозитории AllTheMods/ATM-9, ATM-10, ATM-11 на GitHub и публичный API FTB (modpacks.ch).
Полные книги для ручной проверки (`VORDA_QUEST_BOOKS=<папка со сборками>`) — см. `docs/handoff/studio-quests.md`.
