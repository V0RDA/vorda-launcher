# Как помочь проекту / Contributing

Спасибо, что хотите помочь VORDA Launcher! Код распространяется по GNU GPL версии 3 только
([GPL-3.0-only](LICENSE)); вы можете изучать, изменять и распространять его на условиях этой лицензии.

- **Ошибка или идея** — откройте issue: что делали, что ожидали, что получилось, версия лаунчера и ОС. Журнал запуска
  можно приложить (лаунчер сам убирает из него имя пользователя и токены, но проверьте перед отправкой).
- **Уязвимость** — не в issue, а по адресу из [SECURITY.md](SECURITY.md).
- **Pull request** — только небольшие исправления, и по возможности сначала обсудите их в issue. Перед отправкой:

  ```bash
  cd app && npm test && npm run check
  cd app/src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
  ```

  Отправляя pull request, вы подтверждаете, что вправе предоставить этот вклад, и соглашаетесь на его
  распространение в составе проекта по GNU GPL-3.0-only. Авторские права на ваш вклад остаются у вас.

---

The code is distributed under GNU GPL version 3 only ([GPL-3.0-only](LICENSE)); you may study, modify and
redistribute it under that license. Report security issues privately as described in [SECURITY.md](SECURITY.md).
Small pull requests are welcome. By submitting one, you confirm that you have the right to contribute it and agree
that it may be distributed as part of the project under GNU GPL-3.0-only. You retain copyright in your contribution.
