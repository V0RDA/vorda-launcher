# Как помочь проекту / Contributing

Спасибо, что хотите помочь VORDA Launcher!

- **Ошибка или идея** — откройте issue: что делали, что ожидали, что получилось, версия лаунчера и ОС. Журнал запуска
  можно приложить (лаунчер сам убирает из него имя пользователя и токены, но проверьте перед отправкой).
- **Уязвимость** — не в issue, а по адресу из [SECURITY.md](SECURITY.md).
- **Pull request** — небольшой и про одно изменение. Перед отправкой:

  ```bash
  cd app && npm test && npm run check
  cd app/src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
  ```

  Тексты интерфейса — по-русски, коротко и понятно игроку. Новое поведение — с тестом.

Отправляя pull request, вы соглашаетесь, что ваш вклад распространяется на условиях лицензии этого репозитория.

---

Bug reports and small focused pull requests are welcome. Run the checks above before submitting. Report security issues
privately as described in [SECURITY.md](SECURITY.md). By contributing you agree that your contribution is licensed
under this repository's license.
