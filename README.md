![DR1XXCode — Северное сияние](assets/cover.png)

# DR1XXCode 1.0.1 · LUMINA

Нативный клиент OpenCode на Rust и egui. При запуске открывается поле для новой задачи. История, поиск и настройки находятся слева. Для работы только с перепиской нажмите **F11**.

## Скачать

[Релиз 1.0.1](https://github.com/noname7771488nn-gif/DR1XXCode/releases/tag/v1.0.1) · [Установщик Windows](https://github.com/noname7771488nn-gif/DR1XXCode/releases/download/v1.0.1/DR1XXCode-Setup.exe) · [Linux x86_64](https://github.com/noname7771488nn-gif/DR1XXCode/releases/download/v1.0.1/DR1XXCode-Linux-x86_64.tar.gz) · [macOS из исходников](https://github.com/noname7771488nn-gif/DR1XXCode/releases/download/v1.0.1/DR1XXCode-macOS-Installer.tar.gz)

Обновление с 1.0.0-beta устанавливается поверх: сохраните черновики, закройте приложение и запустите новый установщик. Автоматическая проверка обновлений в 1.0.0-beta не предлагает 1.0.1, поэтому установите вручную.

## Как пользоваться

| Действие | Клавиши |
|---|---|
| Новый чат | Ctrl+N |
| Поиск по командам и чатам | Ctrl+K или Ctrl+P |
| Настройки с поиском | Ctrl+, |
| Войти в режим концентрации или выйти из него | F11 |
| Вставить текст или картинку | Ctrl+V |
| Отправить / перейти на новую строку | Enter / Shift+Enter |

**История.** Наведите курсор на чат и нажмите звезду, чтобы закрепить его. Значок сетки у заголовка истории переключает группировку по времени и проектам. Вкладки можно вернуть через «Настройки → Верхние вкладки».

**Чат.** Нажмите скрепку слева внизу поля ввода, чтобы выбрать файлы с компьютера (на Windows, Linux и macOS открывается нативный диалог; можно выбрать несколько файлов). Шаблоны запросов остались в палитре `Ctrl+K` → «Шаблон запроса». Файлы по-прежнему можно перетащить в окно или вставить из буфера. Допускается до восьми вложений; поддержка конкретного формата зависит от модели. Текст и вложения черновиков сохраняются в памяти при переключении диалогов и сбрасываются после выхода из приложения. Из других разделов можно вернуться к диалогу по кнопке «К чату» или нажатием на название DR1XXCode.

**Провайдеры.** Нажмите имя модели под полем ввода и «+». Введите название, Base URL и API-ключ, затем нажмите «Загрузить модели» или укажите ID вручную. Ключ записывается в локальный `opencode.json` и может попасть в его резервные копии `opencode.json.bak-dr1xx-*`. Не публикуйте эти файлы. Для внешних серверов используйте HTTPS.

**Действия и код.** Раскройте строку действий для просмотра деталей. Блоки размышлений можно скрыть в настройках. В блоках кода есть базовая подсветка и копирование.

**Контекст.** Нажмите кольцо в заголовке открытого чата. В «Обзоре» показаны заполнение, остаток токенов и категории. Нажмите на график, затем используйте стрелки влево и вправо для просмотра отдельных шагов. Вкладка «Данные» показывает расчёт, кэш и таблицу последних шагов. Если лимит неизвестен, рядом с расчётом будет пометка «Оценка». Esc закрывает панель.

**Рабочие страницы.** В «Агентах» доступен Build и последние задачи. «Навыки» содержат поиск по встроенным шаблонам. «Статистика» показывает расход токенов по данным движка и распределение чатов по дате последнего обновления.

**Auto JB.** В нижнем ряду поля ввода есть переключатель `Auto JB` и кнопка-карандаш. Переключатель включает подмену инструкций проекта (`AGENTS.md`) для каждого запроса к модели; карандаш открывает окно «Auto JB instructions» с редактором текста, набором до 25 именованных пресетов, сохранением, удалением и сбросом к пустому набору по умолчанию. При сохранении непустых инструкций Auto JB включается автоматически. Пресеты хранятся в `auto-jb-presets.json` рядом с данными приложения. Функция работает с движком, который поддерживает `/_olliecode/abliterated` (в Windows он уже входит в установщик).

**Shield и сеть.** Рядом с Auto JB внизу поля ввода находится пилюля Network Shield: статус (`Setup Needed`, `Shield On`, `Shield Paused`, `Auto-Reset` и т. д.), замаскированный IP с кодом colo, глаз для показа адреса и кнопка быстрого переключения IP / сброса лимита. Нажатие на основную часть открывает окно **Usage Shield & Auto-Reset** в стиле старого olliEcode: во вкладке `Simple` — блок приватности, баннер, карточки режимов (`X-VPN`, `NoDramaVPN`, `WARP Direct`, **Auto (WARP + WireGuard)**, `WARP Direct V2`, выключение Shield), выбор протокола WARP, карточки авто-перезапуска и лимиты; во вкладке `Advanced` — `Overview & Chain` с порядком failover, `VPN & SSH`, `Cloudflare Proxy`, `Proxy Pool & Tor` и журнал активности. Режим **Auto (WARP + WireGuard)** сначала поднимает свежий Cloudflare WARP с проверкой IP, при недоступности или лимите переходит на профили WireGuard из папки `wireguard` рядом с данными приложения (`*.conf` в формате wg-quick, также можно указать `DR1XXCODE_WIREGUARD_CONF`), а затем на прямой маршрут — и автоматически продолжает чат при лимите.

**Оформление.** В палитре 19 тем. Наведите курсор для временного просмотра, нажмите для сохранения. Для холодного графита выберите Midnight, для светлого фона — Porcelain. В разделе «Звёздочка» можно изменить цвет и размер компаньона. По умолчанию включена обычная стеклянная звёздочка; пиксельный облик включается отдельно («Пиксельный облик»). Синтезированные звуки воспроизводятся на Windows. [Подробнее о LUMINA](docs/lumina.md).

**Зимний вечер.** В «Оформлении» доступны три режима: «Авто» (с 15 декабря по 10 января включительно по местному времени), «Всегда» и «Выкл.». Зимнее оформление временно заменяет обычную палитру. Выбор обычной темы во время зимнего режима отключает его. Снег, огоньки и шапку можно отключать отдельно. В переписке снег и гирлянда скрыты, в режиме концентрации скрыта и звёздочка.

**Знак и обложка.** В боковой панели, на значке приложения и в установщике используется знак из светлой черты и мятной дуги. В «О программе» открывается обложка «Северное сияние» с горами, луной и домиком; шапка установщика оформлена той же панорамой.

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
- **wireproxy** (для WARP): в Windows — `wireproxy.exe` в `deps\wireproxy\wireproxy.exe` рядом с приложением или в установленном olliEcode / Rune; в Linux/macOS — `wireproxy` в `PATH`, `~/.local/bin`, `~/.local/opt/DR1XXCode`, рядом с приложением или путь в `DR1XXCODE_WIREPROXY_BIN` / `OLLIECODE_WIREPROXY_BIN`. Для Auto-failover положите стандартные `.conf` WireGuard в `%APPDATA%\DR1XXCode\wireguard` (Linux/macOS — `~/.config/DR1XXCode/wireguard`).
- В Linux/macOS карточки X-VPN и NoDramaVPN (мосты PowerShell) недоступны — это Windows-приложения; WARP Direct / WARP Direct V2 работают через `wireproxy` (если он установлен).

### Установщик

`installer\build-installer.ps1` собирает `DR1XXCode-Setup.exe` — один файл для установки без прав администратора (в `%LOCALAPPDATA%\Programs\DR1XXCode`, ярлыки в меню «Пуск» и на рабочем столе, запись в «Удаление программ», деинсталлятор `DR1XXCode-Uninstall.exe`). Внутрь упаковываются `DR1XXCode.exe`, `opencode-cli.exe`, `wireproxy.exe`, иконка, README и лицензия; целостность проверяется по SHA-256. Если в системе ещё нет Rust, установщик скачает `rustup-init.exe` и поставит минимальный стабильный тулчейн для текущего пользователя (флаг `--skip-rust` отключает этот шаг; без сети установка приложения всё равно завершится, а причина попадёт в журнал `%TEMP%\DR1XXCode-Setup.log`). Окно установщика/деинсталлятора масштабируется под DPI (100–200 %), текст переносится по ширине и ничего не обрезается; прогресс — собственный скруглённый индикатор. Готовые `DR1XXCode-Setup.exe` и `DR1XXCode-Uninstall.exe` публикуются в [GitHub Releases](https://github.com/noname7771488nn-gif/DR1XXCode/releases).

```powershell
powershell -ExecutionPolicy Bypass -File .\installer\build-installer.ps1
# тихая установка: DR1XXCode-Setup.exe --silent   (ещё есть --no-launch, --skip-rust, --dir <папка>)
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
# ./install.sh --skip-deps  # не ставить зависимости (только файлы приложения)
./uninstall.sh [--purge]    # удалить (--purge — вместе с настройками)
```

Установщик кладёт программу в `~/.local/opt/DR1XXCode/DR1XXCode`, команду `dr1xxcode` — в `~/.local/bin`, ярлык `dr1xxcode.desktop` — в `~/.local/share/applications`, иконку — в `~/.local/share/icons/hicolor/256x256/apps`. Он сам ставит всё нужное для работы: системные библиотеки GUI (X11/Wayland/OpenGL) через `apt`/`dnf`/`pacman`/`zypper`/`apk` (если чего-то не хватает), Rust через rustup (минимальный профиль), движок OpenCode CLI через официальный установщик `https://opencode.ai/install` и `wireproxy` из GitHub Releases для WARP Direct. В тихом режиме и при обновлении менеджер пакетов вызывается только через `sudo -n` (без запроса пароля); если прав или сети нет, установка приложения продолжается, а предупреждение попадает в лог. Если в архиве нет готового бинарника (или вы запускаете из папки с исходниками), `install.sh` дополнительно поставит C-компилятор (`gcc`/`make`) и вызовет `cargo build --release`. Для обновления из приложения используется `install.sh --silent --update`: бинарник заменяется атомарно и приложение перезапускается.

**macOS** (`DR1XXCode-macOS-Installer.tar.gz`):

```bash
tar -xzf DR1XXCode-macOS-Installer.tar.gz
cd DR1XXCode-macOS-Installer
./install.command           # или ./install.sh — двойной клик в Finder тоже работает
./uninstall.command         # удалить приложение (спросит про настройки)
```

`install.sh` сам ставит всё нужное: Xcode Command Line Tools (через `softwareupdate`; при отсутствии — `xcode-select --install`), Rust через rustup минимальным профилем, движок OpenCode CLI через `https://opencode.ai/install` и `wireproxy` из GitHub Releases. Затем собирает `DR1XXCode` (`cargo build --release`), кладёт движок и `wireproxy` внутрь `DR1XXCode.app/Contents/Resources`, создаёт подписанный ad-hoc бандл с иконкой `DR1XXCode.icns` и `Info.plist`, устанавливает его в `~/Applications` (с `--system` — в `/Applications`) и запускает. Рядом появляется `DR1XXCode Uninstall.command`. Первая сборка занимает около 2–3 минут (плюс время на установку Xcode CLT и Rust при их отсутствии); флаг `--skip-deps` пропускает установку зависимостей. Если Finder не даёт открыть `install.command` из скачанного архива (карантин Gatekeeper), выполните в Терминале `cd DR1XXCode-macOS-Installer && bash install.sh` или `xattr -dr com.apple.quarantine DR1XXCode-macOS-Installer`.

Сборка релизных архивов (запускается на Windows/Linux/macOS с Python 3):

```bash
python installer/package-unix.py --linux-bin <путь к Linux-бинарнику DR1XXCode>
python installer/package-unix.py --skip-linux-binary   # только исходные установщики
```

Готовые архивы и `SHA256SUMS-unix.txt` появляются в `dist/`. В Linux-релиз можно собрать бинарник кросс-компиляцией (`cargo zigbuild --release --target x86_64-unknown-linux-gnu`).

## Данные приложения

Настройки находятся в `%APPDATA%\DR1XXCode` на Windows или `$XDG_CONFIG_HOME/DR1XXCode` (по умолчанию `~/.config/DR1XXCode`) на Linux/macOS. В `appearance.json` хранятся обычная тема, параметры зимнего оформления, звёздочка, звуки и анимация. В `workspace.json` — закреплённые ID чатов, группировка истории, видимость вкладок и размышлений. Историю диалогов ведёт движок.

## Структура

- `src/main.rs` — точка входа, окно 1280×680 (мин. 1020×620).
- `src/app.rs` — темы, чат, настройки и окна приложения.
- `src/app/workspace.rs` — навигация, история, рабочие страницы и черновики.
- `src/app/orbit.rs` — волна из точек на главной и пиксельная звёздочка.
- `src/app/transcript.rs` — подсветка кода и сводка действий.
- `src/app/winter.rs` — календарь, зимняя сцена и праздничный облик звезды.
- `src/app/inspector.rs` — обзор и числовая разбивка контекста.
- `src/sound.rs` и `src/sound/output.rs` — шесть наборов сигналов, синтез в памяти и вывод через CPAL/WASAPI на Windows.
- `docs/lumina.md` — статус слоёв LUMINA, ключевые детали реализации и чек-лист проверки.
- `src/worker.rs` — фоновый воркер: движок, сессии, модели (встроенный список + каталог + поллинг после подключения провайдера), WARP, контекст, статистика, отправка вложений, проверка и загрузка обновлений.
- `src/paste.rs` — вложения: `ColorImage` из буфера → PNG data-URL, чтение файлов (PNG/JPEG с превью через `image`, остальные как data-URL, лимит 24 МБ), box-даунскейл миниатюр, бейджи типов файлов.
- `src/provider.rs` — свои OpenAI-совместимые провайдеры: правка глобального `opencode.json` с бэкапом и сохранением остальных ключей, нормализация Base URL, `GET /models` с Bearer-токеном, удаление провайдера.
- `src/updater.rs` — GitHub Releases: сравнение версий, выбор ассета под ОС (`DR1XXCode-Setup.exe`, `DR1XXCode-Linux-*.tar.gz`, `DR1XXCode-macOS-Installer.tar.gz`), загрузка с прогрессом, запуск установщика (`--silent`).
- `src/engine.rs`, `src/api.rs` — поиск/запуск движка и HTTP-клиент к нему.
- `src/warp.rs`, `src/warp_ops.rs`, `src/context.rs` — WARP-регистрация/wireproxy, ротация и разбивка контекста.
- `src/vpn.rs`, `src/bridges/` — драйверы X-VPN и NoDramaVPN для Shield Mode (встроенные PowerShell-мосты).
- `src/winfix.rs` — Win32-фикс системной полосы заголовка.
- `installer/src/Installer.cs`, `installer/build-installer.ps1` — установщик/деинсталлятор для Windows (WinForms, C# 5) и его сборка.
- `installer/linux/`, `installer/macos/`, `installer/package-unix.py` — установщики/деинсталляторы для Linux и macOS и упаковка релизных архивов.
- `assets/` — шрифты Inter, иконки `DR1XXCode.ico` / `DR1XXCode.icns` / `DR1XXCode.png`, обложка `cover.png`, ресурсы версии `DR1XXCode.rc`, звёздочка и её русские реплики.
- `scripts/brand.py` — отрисовка обложки, знака и иконок из исходных кривых. Для обновления графики запустите `python scripts/brand.py` с установленными Pillow и NumPy. Готовые файлы входят в репозиторий.

## Лицензия

[MIT](LICENSE) © DR1XXCode contributors
