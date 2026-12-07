# Книги FTB Quests для тестов Студии (модуль «Квесты»)

Короткие выдержки из настоящих книг сборок каталога — только для `cargo test` (`src/studio_quests/tests.rs`):

| Папка | Сборка | FTB Quests | Формат |
|---|---|---|---|
| `atm9-1.20` | All the Mods 9 (1.20.1) | 2001.x | SNBT, тексты в главах, ключи `{atm9.…}` |
| `atm10-1.21` | All the Mods 10 (1.21.1) | 2101.x | SNBT + `lang/<язык>/chapters/*.snbt` |
| `atm11-26` | All the Mods 11 (26.1) | 26.x | JSON5 + `lang/` |
| `ob-1.16` | FTB OceanBlock (1.16.5) | 1605.x | SNBT, тексты в главах, предметы строкой |
| `sb2-1.12` | FTB StoneBlock 2 (1.12.2) | 1.12 | папка на главу, файл на квест; без `chapters/index.snbt` и `chapter.snbt` (выдержка) |
| `academy-1.12` | FTB Academy (1.12.2), версия 1.4.0 | 1.12 | полный вид 1.12: `file.snbt`, `chapters/index.snbt` (оставлены 3 главы из 13), `chapter.snbt`, квесты с NBT, `reward_tables/index.snbt` |

Источники: репозитории AllTheMods/ATM-9, ATM-10, ATM-11 на GitHub и публичный API FTB (modpacks.ch): StoneBlock 2 и FTB Academy — файлы версии сборки `api.modpacks.ch/public/modpack/<id>/<версия>` (Academy: модпак 1, версия 158 = 1.4.0). Из Academy взяты главы 10341042 (Twilight Forest, все 13 квестов), 7f97d308 (4 квеста из главы) и 0e7d6240 (скрытая служебная глава, 2 квеста), файлы не правились — только список глав в `chapters/index.snbt` укорочен до этих трёх.

Папочного формата 1.16 (папка на главу в `config/ftbquests/quests`) в релизах FTB Quests 1.14–1.16 нет: там глава — один файл `chapters/<имя>.snbt` (ветки 1.14.4/1.15/1.16 репозитория FTBTeam/FTB-Quests). Поэтому выдержки такого формата нет.
Полные книги для ручной проверки (`VORDA_QUEST_BOOKS=<папка со сборками>`) — см. `docs/handoff/studio-quests.md`.
