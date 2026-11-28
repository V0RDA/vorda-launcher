Фикстуры каталога контента (`content_catalog.rs`, тесты).

- `mr-*.json`, `paper-*.json`, `purpur.json` — настоящие ответы Modrinth v2, PaperMC Fill v3 и Purpur v2 (19.11.2026), урезаны
  (changelog, body и списки — короче).
- `cf-real-*.json` — настоящие ответы CurseForge Core API (20.11.2026, ключ владельца `%USERPROFILE%orda-cf-key.txt`;
  сам ключ в фикстуры не попадает), урезаны до нужных полей.
- `cf-search-mods.json`, `cf-files-jei.json`, `cf-proxy-search.json` — собраны вручную по схеме API и прокси playvorda.ru
  (`trimMod`) для крайних случаев: запрет раздачи (`downloadUrl: null`), зависимости всех типов, чужой автор с тем же названием.
