# Безопасность / Security

## Как сообщить об уязвимости

Нашли уязвимость в лаунчере или установщике VORDA — **не создавайте публичный issue**. Напишите нам:

- почта: **playvorda@outlook.com** (тема письма: `Security: <кратко>`);
- или бот поддержки: [t.me/vordasupport_bot](https://t.me/vordasupport_bot) — напишите, что это уязвимость, и мы
  дадим адрес для подробностей.

Опишите, что вы нашли, как это повторить, какую версию лаунчера и ОС проверяли. Ответим в течение нескольких дней,
договоримся о сроках исправления и упомянем вас в описании выпуска, если хотите.

Пожалуйста, не проверяйте уязвимости на чужих аккаунтах и на игровых серверах VORDA, не выкладывайте подробности до
выхода исправления.

## Что входит

- лаунчер (`app/`) и установщик (`installer/`) из этого репозитория;
- обновления лаунчера: они подписаны, ключ проверки подписи вшит в ядро (`app/src-tauri/src/updater.rs`).

Уязвимости сайта playvorda.ru и игровых серверов присылайте на тот же адрес.

## Поддерживаемые версии

Исправления выходят в последней версии лаунчера; лаунчер обновляется сам.

---

**Reporting a vulnerability.** Please do not open a public issue. Email **playvorda@outlook.com** (subject
`Security: <summary>`) or contact [t.me/vordasupport_bot](https://t.me/vordasupport_bot). Include steps to reproduce, the
launcher version and OS. We will reply within a few days and credit you in the release notes if you wish. Only the
latest launcher version receives fixes.
