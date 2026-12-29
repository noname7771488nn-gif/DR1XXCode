# DR1XXCode

Лёгкое нативное десктоп-приложение для чата с кодинг-агентом **OpenCode** — переосмысление интерфейса olliEcode на Rust + egui. Девять тёмных тем (по умолчанию Slate), низкое потребление памяти и быстрый отклик.

> **Скачать установщик:** [GitHub Releases](https://github.com/noname7771488nn-gif/DR1XXCode/releases):
> - **Windows** — `DR1XXCode-Setup.exe` (без прав администратора);
> - **Linux** — `DR1XXCode-Linux-x86_64.tar.gz` (готовый бинарник + `install.sh`) или `DR1XXCode-Linux-Installer.tar.gz` (сборка из исходников на месте);
> - **macOS** — `DR1XXCode-macOS-Installer.tar.gz` (`install.command`: собирает `DR1XXCode.app` и ставит в `~/Applications`).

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
- **Главный экран**: hero-панель со звёздочкой-компаньоном и четыре карточки-подсказки («Объясни код», «Найди баг», «Напиши тесты», «Отрефактори») — клик подставляет заготовку запроса в поле ввода.
- **Футер как в оригинале** — каждая пилюля открывает своё:
  - `v2 beta` — поповер «О программе»: версия, ссылки на GitHub и релизы, проверка обновлений.
  - `Звёздочка, звуки и анимация` — полноценное окно настроек из обновления Shield Protocol 2.1 (вкладки «Звёздочка», «Звуки», «Анимация»): имя питомца, показ звёздочки, размер (88/112/136 px), 8 цветов кристалла, характер (Игривый, Спокойный, Драматичный, Грубиян, Цундере), болтливость, частота прогулок, комментарии, реакции на события, слежение глаз за мышью, свечение настроения, сезонные эффекты, снег и новогодняя шапка, звуки (мастер, интерфейс, питомец, громкость, наборы Кристалл/Мягкий/Аркада), анимация (плавность, характер, уменьшение движения), сброс настроек.
  - `Чат со звёздочкой` — плавающая панель локального чата-компаньона (отвечает без сети, подсказывает про темы, Shield, WARP и обновления).
  - Статус щита (`WARP V2` / `WARP Direct` / `Setup Needed` / `Rotating…`, IP или `•••••••• · OTP`) + глаз (скрыть/показать IP) + стрелка (сменить IP) — открывает Usage Shield.
  - `Appearance | Slate` — модалка выбора темы с мини-превью; имя активной темы показывается в пилюле.
  - `Update to v…` — появляется **только** если в GitHub Releases вышла более новая версия; во время загрузки показывает `Downloading v… · N%`.
- **Темы оформления**: Slate (по умолчанию), Espresso, Oxblood, Aurora, Phosphor, Midnight, Graphite, Neon, Obsidian — палитры взяты из обновления Shield Protocol 2.1 (см. `docs/extracted-from-shield-update.md`). Выбор сохраняется в `%APPDATA%\DR1XXCode\appearance.json` (Linux/macOS — `~/.config/DR1XXCode/appearance.json`) и применяется сразу, вместе с палитрой футера, модалок и чата. Встроенные шрифты Inter.
- **Звёздочка-компаньон**: настоящий глянцевый кристалл из обновления (WebP-арт `PET_STAR_IMAGE`, 384×384, встроен в бинарник) с глазами, которые следят за курсором, бликами, аурой и свечением настроения. Плавает поверх окна, перетаскивается, гуляет по углам, мигает, реагирует на клик/двойной клик (сальто), показывает облачка с русскими репликами из `PET_PHRASES_RU` (включая наборы «Грубиян» и «Цундере», имя питомца в подписи). Цвета кристалла — CSS-фильтры из обновления (sapphire, ruby, diamond, amethyst, gold, emerald, magenta, onyx). Также показана на главном экране, в чате и в окне настроек.
- **Автообновление с GitHub**: при старте (и по кнопке «Проверить обновления») приложение запрашивает `releases/latest`; если тег новее текущей версии, в футере появляется пилюля `Update to v…`. По клику приложение скачивает установщик для своей ОС (`DR1XXCode-Setup.exe` в Windows, `DR1XXCode-Linux-*.tar.gz` в Linux, `DR1XXCode-macOS-Installer.tar.gz` в macOS), запускает его в тихом режиме и закрывается; установщик ставит новую версию и перезапускает DR1XXCode. Для проверки без публикации релиза можно задать `DR1XXCODE_UPDATE_TEST_TAG=v9.9.9`.
- **Кроссплатформенность**: один и тот же код собирается под Windows, Linux и macOS (TLS — rustls, без OpenSSL; системные пути Linux/macOS — XDG и `~/.config/DR1XXCode`).
- **Трей и окно**: собственный заголовок с вкладками, поиск и список чатов, настройки WARP, тосты.

## Сборка

Нужен Rust (stable). Windows:

```powershell
cargo build --release
```

Готовый файл: `target\release\DR1XXCode.exe`. Можно использовать `scripts\build.ps1` (пробрасывает аргументы в `cargo`).

Linux / macOS — та же команда без PowerShell:

```bash
cargo build --release
# Linux:   target/release/DR1XXCode
# macOS:   target/release/DR1XXCode
```

На Linux для сборки нужны только Rust и системный C-компилятор (для кольца `ring`); TLS работает через rustls и не требует OpenSSL. Для запуска GUI нужны обычные библиотеки рабочего стола (X11/Wayland + OpenGL), они подгружаются во время работы. На macOS нужны Xcode Command Line Tools (`xcode-select --install`).

### Зависимости на машине

- **Движок**: OpenCode CLI. В Windows DR1XXCode ищет `opencode-cli.exe` / `opencode.exe` рядом с собой (`resources\opencode-cli.exe`, `desktop-pkg\resources\opencode-cli.exe`), в `%LOCALAPPDATA%\Programs\DR1XXCode` / установленном olliEcode Free / OpenCode Infinite Rune, в `PATH`. В Linux/macOS — `opencode-cli` или `opencode` в `PATH`, в `~/.local/bin`, `~/.local/opt/DR1XXCode`, `~/.opencode/bin`, `~/.bun/bin`, `~/.npm-global/bin`, `/usr/local/bin`, `/opt/homebrew/bin`, `/usr/bin`, а также `Contents/Resources` внутри `DR1XXCode.app`. Всегда можно задать путь явно: `DR1XXCODE_ENGINE_EXE` / `OLLIECODE_RS_ENGINE_EXE` / `OPENCODE_CLI`. Также можно подключиться к уже запущенному движку через `DR1XXCODE_ENGINE_URL` + `DR1XXCODE_ENGINE_PASSWORD`.
- **wireproxy** (для WARP): в Windows — `wireproxy.exe` в `deps\wireproxy\wireproxy.exe` рядом с приложением или в установленном olliEcode / Rune; в Linux/macOS — `wireproxy` в `PATH`, `~/.local/bin`, `~/.local/opt/DR1XXCode`, рядом с приложением или путь в `DR1XXCODE_WIREPROXY_BIN` / `OLLIECODE_WIREPROXY_BIN`.
- В Linux/macOS карточки X-VPN и NoDramaVPN (мосты PowerShell) недоступны — это Windows-приложения; WARP Direct / WARP Direct V2 работают через `wireproxy` (если он установлен).

### Установщик

`installer\build-installer.ps1` собирает `DR1XXCode-Setup.exe` — один файл для установки без прав администратора (в `%LOCALAPPDATA%\Programs\DR1XXCode`, ярлыки в меню «Пуск» и на рабочем столе, запись в «Удаление программ», деинсталлятор `DR1XXCode-Uninstall.exe`). Внутрь упаковываются `DR1XXCode.exe`, `opencode-cli.exe`, `wireproxy.exe`, иконка, README и лицензия; целостность проверяется по SHA-256. Окно установщика/деинсталлятора масштабируется под DPI (100–200 %), текст переносится по ширине и ничего не обрезается; прогресс — собственный скруглённый индикатор. Готовые `DR1XXCode-Setup.exe` и `DR1XXCode-Uninstall.exe` публикуются в [GitHub Releases](https://github.com/noname7771488nn-gif/DR1XXCode/releases).

```powershell
powershell -ExecutionPolicy Bypass -File .\installer\build-installer.ps1
# тихая установка: DR1XXCode-Setup.exe --silent   (ещё есть --no-launch, --dir <папка>)
```

Нужны .NET Framework 4.x (`csc.exe` входит в Windows) и установленный olliEcode Free (из него берутся `opencode-cli.exe` и `wireproxy.exe`; можно указать `-EngineDir`). Готовый установщик и `DR1XXCode-Uninstall.exe` появятся в `dist\`.

### Установщики для Linux и macOS

Скрипты лежат в `installer/linux/` и `installer/macos/`, а упаковка релизных архивов — в `installer/package-unix.py`.

**Linux** (`DR1XXCode-Linux-x86_64.tar.gz` — готовый бинарник; `DR1XXCode-Linux-Installer.tar.gz` — сборка из исходников):

```bash
tar -xzf DR1XXCode-Linux-x86_64.tar.gz
cd DR1XXCode-Linux-x86_64
./install.sh                # для текущего пользователя, без root
# ./install.sh --system     # в /opt/DR1XXCode (через sudo)
# ./install.sh --silent     # тихий режим, лог в /tmp/DR1XXCode-install.log
./uninstall.sh [--purge]    # удалить (--purge — вместе с настройками)
```

Установщик кладёт программу в `~/.local/opt/DR1XXCode/DR1XXCode`, команду `dr1xxcode` — в `~/.local/bin`, ярлык `dr1xxcode.desktop` — в `~/.local/share/applications`, иконку — в `~/.local/share/icons/hicolor/256x256/apps`. Если в архиве нет готового бинарника (или вы запускаете из папки с исходниками), `install.sh` сам вызовет `cargo build --release`, а при отсутствии Rust — установит rustup. Для обновления из приложения используется `install.sh --silent --update`: бинарник заменяется атомарно и приложение перезапускается.

**macOS** (`DR1XXCode-macOS-Installer.tar.gz`):

```bash
tar -xzf DR1XXCode-macOS-Installer.tar.gz
cd DR1XXCode-macOS-Installer
./install.command           # или ./install.sh — двойной клик в Finder тоже работает
./uninstall.command         # удалить приложение (спросит про настройки)
```

`install.sh` проверяет наличие Rust (при отсутствии ставит rustup минимальным профилем), собирает `DR1XXCode` (`cargo build --release`), создаёт подписанный ad-hoc бандл `DR1XXCode.app` с иконкой `DR1XXCode.icns` и `Info.plist`, кладёт его в `~/Applications` (с `--system` — в `/Applications`) и запускает. Рядом появляется `DR1XXCode Uninstall.command`. Требуются Xcode Command Line Tools (`xcode-select --install`) и около 2–3 минут на первую сборку. Если Finder не даёт открыть `install.command` из скачанного архива (карантин Gatekeeper), выполните в Терминале `cd DR1XXCode-macOS-Installer && bash install.sh` или `xattr -dr com.apple.quarantine DR1XXCode-macOS-Installer`.

Сборка релизных архивов (запускается на Windows/Linux/macOS с Python 3):

```bash
python installer/package-unix.py --linux-bin <путь к Linux-бинарнику DR1XXCode>
python installer/package-unix.py --skip-linux-binary   # только исходные установщики
```

Готовые архивы и `SHA256SUMS-unix.txt` появляются в `dist/`. В Linux-релиз можно собрать бинарник кросс-компиляцией (`cargo zigbuild --release --target x86_64-unknown-linux-gnu`).

## Данные приложения

Настройки и журналы WARP хранятся в `%APPDATA%\DR1XXCode` в Windows и в `~/.config/DR1XXCode` (`$XDG_CONFIG_HOME/DR1XXCode`) в Linux/macOS. Там же лежат `appearance.json` (тема и все настройки звёздочки/звуков/анимации: `theme`, `star`, `star_name`, `star_color`, `star_size`, `star_personality`, `star_chattiness`, `star_wander`, `star_comments`, `star_events`, `star_eyes`, `star_mood_glow`, `star_seasonal`, `star_snow_pile`, `star_hat_auto`, `star_x`, `star_y`, `sounds`, `sounds_ui`, `sounds_pet`, `sounds_volume`, `sounds_pack`, `motion`, `motion_style`, `motion_respect`), `shield-mode.json` и `DR1XXCode-egress.json`.

## Структура

- `src/main.rs` — точка входа, окно 1280×680 (мин. 1020×620).
- `src/app.rs` — весь UI на egui: 9 тем и палитра, заголовок, главный экран со звёздочкой и подсказками, карточка чата, composer, контекстная панель, футер с пилюлями, поповер «О программе», чат со звёздочкой, модалки Appearance и «Звёздочка, звуки и анимация», плавающий питомец, Usage Shield и тосты.
- `src/worker.rs` — фоновый воркер: движок, сессии, модели (встроенный список + каталог), WARP, контекст, проверка и загрузка обновлений.
- `src/updater.rs` — GitHub Releases: сравнение версий, выбор ассета под ОС (`DR1XXCode-Setup.exe`, `DR1XXCode-Linux-*.tar.gz`, `DR1XXCode-macOS-Installer.tar.gz`), загрузка с прогрессом, запуск установщика (`--silent`).
- `src/engine.rs`, `src/api.rs` — поиск/запуск движка и HTTP-клиент к нему.
- `src/warp.rs`, `src/warp_ops.rs`, `src/context.rs` — WARP-регистрация/wireproxy, ротация и разбивка контекста.
- `src/vpn.rs`, `src/bridges/` — драйверы X-VPN и NoDramaVPN для Shield Mode (встроенные PowerShell-мосты).
- `src/winfix.rs` — Win32-фикс системной полосы заголовка.
- `installer/src/Installer.cs`, `installer/build-installer.ps1` — установщик/деинсталлятор для Windows (WinForms, C# 5) и его сборка.
- `installer/linux/`, `installer/macos/`, `installer/package-unix.py` — установщики/деинсталляторы для Linux и macOS и упаковка релизных архивов.
- `assets/` — шрифты Inter, иконки `DR1XXCode.ico` / `DR1XXCode.icns` / `DR1XXCode.png`, ресурсы версии `DR1XXCode.rc`, арт звезды из обновления (`star_pet.webp`, сырой `star_pet.rgba` 384×384) и русские реплики питомца (`star_phrases.json`).

## Лицензия

[MIT](LICENSE) © DR1XXCode contributors
