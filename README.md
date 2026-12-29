# DR1XXCode

Лёгкое нативное десктоп-приложение для чата с кодинг-агентом **OpenCode** в новом интерфейсе **LUMINA** на Rust + egui. 19 тем (тёмные, светлые и OLED; по умолчанию Carbon Mint), плавные анимации, командная палитра, синтезированные звуки, низкое потребление памяти и быстрый отклик.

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
- **LUMINA — навигация и рабочие страницы**: слева панель с брендом `DR1XXCode · LUMINA`, кнопкой «Новый чат», разделами **Главная / Агенты / Статистика / Навыки**, историей чатов, статусами движка и WARP V2 и кнопкой «Оформление» с именем активной темы. Панель плавно сворачивается в узкую рейку (56 px) кнопкой в шапке или в самой панели; кнопка меню в верхней панели тоже переключает её. «Агенты» — карточки ролей (Build доступен, Plan / Orchestrator / Reviewer в разработке) и карточка звёздочки; «Статистика» — плитки чатов/успешных/ошибок/токенов, график активности за 7 дней с реальными днями недели, сводка контекста текущего чата и последние чаты; «Навыки» — карточки встроенных возможностей, открывающие свои разделы.
- **LUMINA — главный экран**: hero-экран с кольцом из ~300–420 частиц вокруг звёздочки-компаньона (золотое сечение, эллипс, волны, пыль на внешних орбитах, отталкивание и подсветка у курсора, взгляд звёздочки за мышью, созвездия-нити между якорями и редкая падающая звезда); звёздочка спокойно сидит в центре орбиты слегка на боку, дышит, покачивается, здоровается пузырём-приветствием, а по клику подпрыгивает с салютом искр. Когда главный экран исчезает (открыт чат или другая страница), компаньон красиво перелетает по дуге со шлейфом в свой угол и обратно; в углу его можно перетаскивать, кликать и дважды кликать (кувырок). Под кольцом — надзаголовок `DR1XXCODE · LUMINA · v1.1.0`, «С чего начнём?», подсказка и четыре карточки-подсказки («Объясни код», «Найди баг», «Напиши тесты», «Отрефактори») — клик подставляет заготовку запроса в поле ввода. Если звёздочка выключена, в центре кольца показывается векторная эмблема-звезда.
- **LUMINA — Motion**: плавные и мягкие анимации по всему приложению — сворачивание сайдбара, fade+slide страниц, bloom героя, появление реплик чата каскадом (только новые, без перезапуска при обновлении), fade+slide модалок, пикера моделей, сайдбара-дровера, поповеров и командной палитры, hover-переходы кнопок и пилюль, полёт звезды. Всё уважает переключатель `motion` и стиль `motion_style` (subtle / balanced / playful).
- **LUMINA — командная палитра**: `Ctrl+K` или `Ctrl+P` (и кнопка поиска в шапке) открывают палитру команд и чатов: Новый чат, страницы, Оформление, Сменить тему, Usage Shield и WARP, настройки звёздочки, чат со звёздочкой, О программе, свернуть панель и быстрый поиск по истории чатов; навигация `↑/↓`, `Enter`, `Esc`, звуки открытия/закрытия.
- **LUMINA — звуки**: собственный синтезатор WAV (44.1 кГц, моно, 16 бит) в `src/sound.rs` без внешних крейтов и аудиофайлов в репозитории; 6 наборов — **Кристалл**, **Бархат**, **Пузырьки**, **Цифровой**, **Механика**, **Аркада**. 15 интерфейсных звуков: запуск, новый чат, отправка, ответ, завершение, ошибка, смена темы, открытие/закрытие панелей и модалок, переключения, клики, предпросмотр, взлёт и посадка звёздочки, а также отдельные мотивы питомца по эмоциям (радость, восторг, сон, обида, любопытство). На Windows проигрывание через `winmm::PlaySoundW` (асинхронно), WAV-файлы кэшируются в `%APPDATA%\DR1XXCode\sounds\<набор>-v2-<громкость>\`; на других ОС звук тихо отключается. Старый набор `soft` автоматически заменяется на `velvet` («Бархат»).
- **Футер как в оригинале** — каждая пилюля открывает своё:
  - `v2 beta` — поповер «О программе»: версия, ссылки на GitHub и релизы, проверка обновлений.
  - `Звёздочка, звуки и анимация` — полноценное окно настроек из обновления Shield Protocol 2.1 (вкладки «Звёздочка», «Звуки», «Анимация»): имя питомца, показ звёздочки, размер (88/112/136 px), 8 цветов кристалла, характер (Игривый, Спокойный, Драматичный, Грубиян, Цундере), болтливость, частота прогулок, комментарии, реакции на события, слежение глаз за мышью, свечение настроения, сезонные эффекты, снег и новогодняя шапка, звуки (мастер, интерфейс, питомец, громкость, наборы Кристалл/Бархат/Пузырьки/Цифровой/Механика/Аркада и кнопка «Проиграть звук»), анимация (плавность, характер, уменьшение движения), сброс настроек.
  - `Чат со звёздочкой` — плавающая панель локального чата-компаньона (отвечает без сети, подсказывает про темы, Shield, WARP и обновления).
  - Статус щита (`WARP V2` / `WARP Direct` / `Setup Needed` / `Rotating…`, IP или `•••••••• · OTP`) + глаз (скрыть/показать IP) + стрелка (сменить IP) — открывает Usage Shield.
  - `Appearance | Carbon Mint` — модалка выбора темы с прокручиваемой сеткой из 15 мини-превью; имя активной темы показывается в пилюле и в сайдбаре.
  - `Update to v…` — появляется **только** если в GitHub Releases вышла более новая версия; во время загрузки показывает `Downloading v… · N%`.
- **Темы оформления (15)**: LUMINA — **Carbon Mint** (по умолчанию: графит и свежая мята), **Cherry**, **Forest**, **Amethyst**, **Sunset**, **OLED**; из обновления Shield Protocol 2.1 — Slate, Espresso, Oxblood, Aurora, Phosphor, Midnight, Graphite, Neon, Obsidian (см. `docs/extracted-from-shield-update.md`). Все темы тёмные; светлые (Porcelain, Sakura, Arctic, Moonlight) запланированы в LUMINA. Выбор сохраняется в `%APPDATA%\DR1XXCode\appearance.json` (Linux/macOS — `~/.config/DR1XXCode/appearance.json`) и применяется сразу, вместе с палитрой сайдбара, футера, модалок и чата; старые настройки без `theme_v2` с темой `slate` один раз мигрируют на `carbon`. Встроенные шрифты Inter.
- **Звёздочка-компаньон**: настоящий глянцевый кристалл из обновления (WebP-арт `PET_STAR_IMAGE`, 384×384, встроен в бинарник) с глазами, которые следят за курсором, бликами, аурой и свечением настроения. Плавает поверх окна, перетаскивается, гуляет по углам, мигает, реагирует на клик/двойной клик (сальто), показывает облачка с русскими репликами из `PET_PHRASES_RU` (включая наборы «Грубиян» и «Цундере», имя питомца в подписи). Цвета кристалла — CSS-фильтры из обновления (sapphire, ruby, diamond, amethyst, gold, emerald, magenta, onyx). Также показана на главном экране, в чате и в окне настроек.
- **Автообновление с GitHub**: при старте (и по кнопке «Проверить обновления») приложение запрашивает `releases/latest`; если тег новее текущей версии, в футере появляется пилюля `Update to v…`. По клику приложение скачивает установщик для своей ОС (`DR1XXCode-Setup.exe` в Windows, `DR1XXCode-Linux-*.tar.gz` в Linux, `DR1XXCode-macOS-Installer.tar.gz` в macOS), запускает его в тихом режиме и закрывается; установщик ставит новую версию и перезапускает DR1XXCode. Для проверки без публикации релиза можно задать `DR1XXCODE_UPDATE_TEST_TAG=v9.9.9`.
- **Кроссплатформенность**: один и тот же код собирается под Windows, Linux и macOS (TLS — rustls, без OpenSSL; системные пути Linux/macOS — XDG и `~/.config/DR1XXCode`).
- **Трей и окно**: собственный заголовок с вкладками, поиск и список чатов, настройки WARP, тосты.

## LUMINA

LUMINA — новый визуальный язык DR1XXCode: графит и светлая бумага, мятный акцент, мягкие скругления, стеклянные подсветки, звёздная пыль, плавные анимации и синтезированные звуки. Полный статус слоёв — в [`docs/lumina.md`](docs/lumina.md).

Что работает в версии 1.1.0:

1. **Foundation** — 19 тем (15 тёмных, включая `OLED`, и 4 светлых — `Porcelain`, `Sakura`, `Arctic`, `Moonlight`), `Theme`-токены и `is_light`, миграция `slate → carbon` по маркеру `theme_v2`, `Sfx`-наборы.
2. **Layout** — левая навигационная панель (плавно разворачивается на 216 px и сворачивается в рейку 56 px), разделы **Главная / Агенты / Статистика / Навыки**, история чатов, статусы движка и WARP V2, кнопка «Оформление».
3. **Lumina** — герой-экран с кольцом частиц, созвездиями и падающей звездой, звёздочка-компаньон в центре орбиты и её перелёты в угол, пузырь приветствия, салют искр по клику.
4. **Sound** — 6 синтезированных наборов WAV, 15 интерфейсных звуков (включая взлёт и посадку звёздочки) и мотивы питомца, громкость и предпросмотр в настройках.
5. **Motion** — плавные переходы страниц, каскад реплик чата, fade+slide модалок и поповеров, hover-переходы, уважение `motion` / `motion_style`.
6. **Chat / Personalization** — мягкое свечение композера, адаптация под светлые темы, прокручиваемая сетка из 19 тем, описания звуковых наборов, звёздочка 2.0.
7. **Features** — командная палитра `Ctrl+K` / `Ctrl+P` с командами и поиском по чатам.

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

Настройки и журналы WARP хранятся в `%APPDATA%\DR1XXCode` в Windows и в `~/.config/DR1XXCode` (`$XDG_CONFIG_HOME/DR1XXCode`) в Linux/macOS. Там же лежат `appearance.json` (тема и все настройки звёздочки/звуков/анимации: `theme`, `star`, `star_name`, `star_color`, `star_size`, `star_personality`, `star_chattiness`, `star_wander`, `star_comments`, `star_events`, `star_eyes`, `star_mood_glow`, `star_seasonal`, `star_snow_pile`, `star_hat_auto`, `star_x`, `star_y`, `sounds`, `sounds_ui`, `sounds_pet`, `sounds_volume`, `sounds_pack`, `motion`, `motion_style`, `motion_respect`, `theme_v2`), `shield-mode.json` и `DR1XXCode-egress.json`. Синтезированные звуки кэшируются в `%APPDATA%\DR1XXCode\sounds\<набор>-v2-<громкость>\` (Windows, WAV 44.1 кГц).

## Структура

- `src/main.rs` — точка входа, окно 1280×680 (мин. 1020×620).
- `src/app.rs` — весь UI на egui: 19 тем LUMINA и палитра, сайдбар с разделами «Главная / Агенты / Статистика / Навыки», заголовок, LUMINA-герой с кольцом частиц, созвездиями и падающей звездой, карточка чата с каскадным появлением реплик, composer со свечением фокуса, контекстная панель, футер с пилюлями, поповер «О программе», чат со звёздочкой, командная палитра, модалки Appearance и «Звёздочка, звуки и анимация», плавающий питомец с перелётами, Usage Shield и тосты.
- `src/sound.rs` — синтезатор звуков LUMINA: 6 наборов, WAV 44.1 кГц/16 бит, кэш, `prewarm()`, `play()`, `play_pet()`, `PlaySoundW` на Windows.
- `docs/lumina.md` — статус слоёв LUMINA, ключевые детали реализации и чек-лист проверки.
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
