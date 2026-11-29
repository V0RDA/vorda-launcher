# Как помочь проекту / Contributing

Спасибо, что хотите помочь VORDA Launcher! Код открыт для проверки, но это не open source (см. [LICENSE](LICENSE)),
поэтому главный способ помочь — сообщать о проблемах.

- **Ошибка или идея** — откройте issue: что делали, что ожидали, что получилось, версия лаунчера и ОС. Журнал запуска
  можно приложить (лаунчер сам убирает из него имя пользователя и токены, но проверьте перед отправкой).
- **Уязвимость** — не в issue, а по адресу из [SECURITY.md](SECURITY.md).
- **Pull request** — только небольшие исправления, и по возможности сначала обсудите их в issue. Перед отправкой:

  ```bash
  cd app && npm test && npm run check
  cd app/src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
  ```

  Отправляя pull request, вы передаёте VORDA право использовать, изменять и распространять ваш вклад в составе
  лаунчера на любых условиях, а сами сохраняете авторство.

---

The code is source-available, not open source (see [LICENSE](LICENSE)). Bug reports are the main way to help.
Report security issues privately as described in [SECURITY.md](SECURITY.md). Small pull requests are welcome; by
submitting one you grant VORDA the right to use, modify and distribute your contribution as part of the launcher
under any terms, while keeping your authorship.
