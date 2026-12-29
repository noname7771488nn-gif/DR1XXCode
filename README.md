# DR1XXCode

Лёгкое нативное десктоп-приложение для чата с кодинг-агентом **OpenCode** — переосмысление интерфейса olliEcode на Rust + egui. Тёмная тема Slate, мягче и спокойнее оригинала, низкое потребление памяти и быстрый отклик.

> Исходный код: [https://github.com/noname7771488nn-gif/DR1XXCode](https://github.com/noname7771488nn-gif/DR1XXCode) · лицензия [MIT](LICENSE). Проект не связан с olliEcode / OpenCode; это независимый клиент к локальному движку `opencode-cli`.

## Возможности

- **Чат с движком OpenCode**: сессии, вкладки, потоковые сообщения, инструменты, размышления, ошибки, контекстное меню, вложения-код в Markdown.
- **Модели из коробки**: меню моделей всегда заполнено — 9 бесплатных моделей провайдера `opencode` (DeepSeek V4.1 Flash Free, Muse Ember, Flint, Hy4, Iceman, Nemotron, MiMo, Big Pickle) встроены в приложение и показываются сразу после запуска, даже если движок ещё не ответил или его каталог пуст. При наличии каталога движка список подтягивается из `/api/model`.
- **Контекст**: кольцо токенов в шапке открывает панель с процентом использования, лимитом, кешем, пропорциональными плитками категорий, графиком «Добавлено со временем», таблицей сессии, «Настройками и правилами» и переключателем `Raw`.
- **Usage Shield & Auto-Reset** — модалка как в olliEcode (Simple / Advanced), 4 рабочие карточки Shield Mode:
  - **X-VPN + Auto Reset** — перезапуск X-VPN (Protocol → TCP) и автопродолжение чата после сброса лимита.
  - **NoDramaVPN + Auto Reset** — подключение NoDramaVPN (Shadow / OpenVPN TCP, локация Auto) и автопродолжение чата.
  - **WARP Direct + Auto Reset** — классический сохранённый профиль WARP (порт 40110+).
  - **WARP Direct V2 + Auto Reset** — всегда новый чистый IP: регистрация WARP → проверка, что IP не использовался → probe-сессия → маршрут движка; журнал использованных IP, история, настройки (15 попыток, бесконечная ротация, авто-продолжение чата, авто-ротация при лимите бесплатной модели).
  - Режим хранится в `%APPDATA%\DR1XXCode\shield-mode.json`, зеркало egress-конфига — в `%APPDATA%\DR1XXCode\DR1XXCode-egress.json`. Привилегированные мосты X-VPN/NoDrama кладутся в `%LOCALAPPDATA%\DR1XXCode\shield`.
- **Тема**: тёмная «Slate» с мягкими границами и скруглениями; встроенные шрифты Inter.
- **Трей и окно**: собственный заголовок с вкладками, поиск и список чатов, настройки WARP, тосты.

## Сборка

Нужен Rust (stable, `x86_64-pc-windows-gnu` или MSVC):

```powershell
cargo build --release
```

Готовый файл: `target\release\DR1XXCode.exe`. Можно использовать `scripts\build.ps1` (пробрасывает аргументы в `cargo`).

### Зависимости на машине

- **Движок**: `opencode-cli.exe` (`opencode-cli serve`). DR1XXCode ищет его рядом с собой (`opencode-cli.exe`, `resources\opencode-cli.exe`, `desktop-pkg\resources\opencode-cli.exe`), в `%LOCALAPPDATA%\Programs\DR1XXCode` / установленном olliEcode Free / OpenCode Infinite Rune, в `PATH`, либо берёт путь из переменных `DR1XXCODE_ENGINE_EXE` / `OLLIECODE_RS_ENGINE_EXE` / `OPENCODE_CLI`. Также можно подключиться к уже запущенному движку через `DR1XXCODE_ENGINE_URL` + `DR1XXCODE_ENGINE_PASSWORD`.
- **wireproxy** (для WARP): `wireproxy.exe` в `deps\wireproxy\wireproxy.exe` рядом с приложением или в установленном olliEcode / Rune.

### Установщик для подписчиков

`installer\build-installer.ps1` собирает `DR1XXCode-Setup.exe` — один файл для установки без прав администратора (в `%LOCALAPPDATA%\Programs\DR1XXCode`, ярлыки в меню «Пуск» и на рабочем столе, запись в «Удаление программ», деинсталлятор `DR1XXCode-Uninstall.exe`). Внутрь упаковываются `DR1XXCode.exe`, `opencode-cli.exe`, `wireproxy.exe`, иконка, README и лицензия; целостность проверяется по SHA-256.

```powershell
powershell -ExecutionPolicy Bypass -File .\installer\build-installer.ps1
# тихая установка: DR1XXCode-Setup.exe --silent   (ещё есть --no-launch, --dir <папка>)
```

Нужны .NET Framework 4.x (`csc.exe` входит в Windows) и установленный olliEcode Free (из него берутся `opencode-cli.exe` и `wireproxy.exe`; можно указать `-EngineDir`). Готовый установщик и `DR1XXCode-Uninstall.exe` появятся в `dist\`.

## Данные приложения

Настройки и журналы WARP хранятся в `%APPDATA%\DR1XXCode` (при первом запуске после переименования данные автоматически переносятся из `%APPDATA%\olliecode-rs`).

## Структура

- `src/main.rs` — точка входа, окно 1280×680 (мин. 1020×620).
- `src/app.rs` — весь UI на egui: тёмная палитра, заголовок, карточка чата, composer, контекстная панель, WARP-модалка, тосты.
- `src/worker.rs` — фоновый воркер: движок, сессии, модели (встроенный список + каталог), WARP, контекст.
- `src/engine.rs`, `src/api.rs` — поиск/запуск движка и HTTP-клиент к нему.
- `src/warp.rs`, `src/warp_ops.rs`, `src/context.rs` — WARP-регистрация/wireproxy, ротация и разбивка контекста.
- `src/vpn.rs`, `src/bridges/` — драйверы X-VPN и NoDramaVPN для Shield Mode (встроенные PowerShell-мосты).
- `src/winfix.rs` — Win32-фикс системной полосы заголовка.
- `installer/` — установщик/деинсталлятор (WinForms, C# 5) и скрипт сборки `build-installer.ps1`.
- `assets/` — шрифты Inter, иконка и ресурсы версии `DR1XXCode.ico` / `DR1XXCode.rc`.

## Лицензия

[MIT](LICENSE) © DR1XXCode contributors
