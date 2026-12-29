# LUMINA — статус слоёв, что реализовано и как проверять

LUMINA — собственный визуальный язык DR1XXCode (вдохновлён свежим olliEcode, но со своим характером):
графит и светлая бумага, мятный акцент, мягкие скругления, стеклянные подсветки, звёздная пыль, плавные
анимации и синтезированные звуки. Версия остаётся **1.1.0**.

## Слои

| # | Слой | Статус | Что сделано |
|---|------|--------|-------------|
| 1 | Foundation | готово | 19 тем: 15 тёмных (включая `OLED`) и 4 светлых (`Porcelain`, `Sakura`, `Arctic`, `Moonlight`); поле `Theme::is_light`; миграция `slate → carbon` по `theme_v2`; `src/sound.rs` |
| 2 | Layout | готово | Левая панель 216 px / рейка 56 px с анимированным сворачиванием, разделы Главная / Агенты / Статистика / Навыки, история чатов (с раскладкой под рейку и панель), статусы движка и WARP V2, «Оформление» |
| 3 | Lumina | готово | Hero-экран: кольцо 300–420 частиц (золотое сечение, эллипс 0.80, волны, пыль, отталкивание/подсветка курсором), 4-лучевые искры, компаньон в центре орбиты (или векторная эмблема `paint_lumina_star`, если звёздочка выключена), созвездия-нити и падающая звезда (Star 2.0) |
| 4 | Sound | готово | 6 наборов (`crystal`, `velvet`, `bubble`, `digital`, `mechanical`, `arcade`), 15 интерфейсных cue (`Launch/NewChat/Send/Done/Receive/Toggle/Open/Close/Error/Theme/Star/Click/Preview/Fly/Land`) + 6 мотивов питомца, WAV 44.1 кГц mono 16 бит, `CUE_VERSION = 2`, кэш, `prewarm()`, `PlaySoundW` |
| 5 | Motion | готово | Сворачивание/разворачивание сайдбара с cross-fade, fade+slide страниц и смены чата (staggered-каскад реплик), bloom hero-экрана, fade+slide модалок (Оформление, WARP/Shield, Звёздочка, модель-пикер, командная палитра, сайдбар-дровер, поповеры), hover-переходы, перелёт звёздочки hero ⇄ угол, `motion_factor`/`motion_style` (`subtle`/`balanced`/`playful`), полное уважение `prefs.motion` |
| 6 | Chat | готово | Мягкое свечение композера, каскадное появление реплик (fade + slide-up, только новые), адаптивные под светлые темы карточки ошибок, блоки кода, строки инструментов/размышлений, пузырь пользователя, кнопка микрофона с accent-hover, тёмный тост |
| 7 | Personalization | готово | Модалка «Оформление» с 19 палитрами (тёмные, светлые, OLED) и превью на токенах темы; `Sfx::Theme` при выборе; «Звёздочка, звуки и анимация» (вкладки Звёздочка / Звуки / Анимация), живой предпросмотр |
| 8 | Features | готово | **Командная палитра** `Ctrl+K` / `Ctrl+P` (и кнопка поиска в шапке): команды + поиск по чатам, `↑/↓/Enter/Esc`, звуки, анимация; кнопка «Сменить тему» в палитре |
| 9 | Polish | готово | Светлая адаптация всех поверхностей, доводка hero-звезды, пузырь питомца и искры-салют по клику, ESC закрывает поповеры, модалка закрывает конкурирующие поповеры |
| 10 | Release | готово | Установщик Windows, Linux/macOS архивы, `SHA256SUMS`, заливка ассетов `v1.1.0` (`--clobber`) |

## Ключевые детали реализации

### `src/app.rs`

- **Темы.** `themes()` — 19 палитр; `light_theme(...)` строит светлые (`Porcelain`, `Sakura`, `Arctic`, `Moonlight`);
  `is_light()`, `ink_line`, `slate_line`, `hover_overlay`, `user_bubble`, `send_btn` учитывают светлоту.
- **Hero и звезда.** `render_welcome` рисует орбиту, созвездия (нити между якорными частицами), комету, падающую
  звезду; при `prefs.star` вызывает `paint_lumina_aura` и объявляет `hero_star_anchor`, а сам компаньон рисуется
  поверх через `show_star_pet` (в центре орбиты, наклон `-0.17 + sin(...)`). `paint_lumina_star` — векторная
  эмблема, если звёздочка выключена.
- **Компаньон и перелёты.** `render_star_pet`: покой в hero (дыхание, лёгкое покачивание, взгляд за курсором,
  моргание, поп), перелёт `StarFlight` по квадратичной Безье со шлейфом искр, наклоном по траектории и звуками
  `Sfx::Fly`/`Sfx::Land`; в углу — свободное поведение (блуждание, перетаскивание, клики, двойной клик-кувырок,
  пузырь реплик, искры-салют `paint_pet_burst`). При `!prefs.motion` перелёты мгновенные и без звуков.
- **Пузырь питомца.** `paint_pet_bubble` — общий для hero (справа от звезды) и угла (над/под питомцем), с
  плавным появлением/затуханием.
- **Motion-состояния.** `nav_anim`, `page_anim`, `welcome_anim`, `appear_anim`, а также `warp_anim`,
  `star_pop_anim`, `about_anim`, `star_chat_anim`, `sidebar_anim`, `picker_anim`, `palette_anim`; хелпер
  `advance_anim(cur, open, dt, dur)`; все они сбрасываются при `!prefs.motion`.
- **Каскад реплик.** `render_chat_scroll` сравнивает ключи реплик с прошлым кадром (`turn_anim_keys`), новые
  хвостовые реплики въезжают с задержкой `0.028 c × позиция` (до 8 последних), `render_turn` применяет
  прозрачность и сдвиг; обновления уже показанных реплик не перезапускают анимацию.
- **Командная палитра.** `toggle_palette` / `render_command_palette`: команды (Новый чат, страницы, Оформление,
  Сменить тему, Usage Shield, настройки звёздочки, чат со звёздочкой, О программе, свернуть панель) и чаты из
  `self.sessions`; поиск по нескольким словам; `Ctrl+K`/`Ctrl+P` — глобально в `App::ui`.
- **Звуки интерфейса.** `play_sfx(Sfx::…)` на навигации, открытии/закрытии модалок и поповеров, выборе темы,
  модели, варианта, отправке, завершении/ошибке, запуске, полёте и посадке звезды.
- **Окружение для тестов.** `DR1XXCODE_WINDOW_TITLE` (заголовок окна) и `DR1XXCODE_DATA_DIR` (каталог
  `appearance.json`/кэшей) читаются в `main.rs` и `app.rs`/`sound.rs`; в обычном запуске не заданы.

### `src/sound.rs`

- `Sfx::{Launch, NewChat, Send, Done, Receive, Toggle, Open, Close, Error, Theme, Star, Click, Preview, Fly, Land}`;
  мотивы питомца `PET_JOY / EXCITED / SLEEPY / OFFENDED / CURIOUS / HAPPY`.
- `CUE_VERSION = 2`: кэш `%APPDATA%\DR1XXCode\sounds\<pack>-v2-<vol>\<cue>.wav` пересоздаётся с новыми cue.
- `prewarm()` в фоновом потоке; `play(...)`/`play_pet(...)` с throttle; на не-Windows — тихий no-op.

## Проверка

Среда сборки Windows:

```powershell
$env:RUSTUP_HOME='D:\rust\rustup'; $env:CARGO_HOME='D:\rust\cargo'
$env:TEMP='D:\opencode-tools\tmp'; $env:TMP='D:\opencode-tools\tmp'
$env:PATH='D:\rust\rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;D:\rust\cargo\bin;'+$env:PATH
$env:CARGO_TARGET_DIR='D:\opencode-tools\olliecode-rs-target'
cargo build --release --message-format=short
```

Проверено вручную (изолированный инстанс с `DR1XXCODE_WINDOW_TITLE='DR1XXCode Test'` и
`DR1XXCODE_DATA_DIR=D:\opencode-tools\tmp\drx_test_data`):

- hero-звезда в центре орбиты с приветствием, клик — поп + салют искр + реплика; перелёт в угол и обратно;
- светлые темы `Porcelain`, `Sakura`, `Arctic`, `Moonlight`: главная, страницы, модалки Оформления, WARP/Shield,
  настроек звёздочки, модель-пикера, чата со звёздочкой, чата с ошибкой/размышлениями/списками, статистики;
- командная палитра: `Ctrl+K`, поиск «агент», Enter → страница «Агенты»; `Ctrl+P`, поиск чата, `Esc`;
- каскад реплик при открытии чата, ESC закрывает чат со звёздочкой, модалки закрывают поповеры.

## Известные ограничения

- Звуки реально воспроизводятся только на Windows (`winmm::PlaySoundW`); на Linux/macOS — no-op.
- В «Агентах» реально работает режим Build; Plan / Orchestrator / Reviewer — визуальные заглушки.
- Позиция питомца в углу — пользовательская (`star_x`, `star_y` в `appearance.json`); её можно перетащить.
- Статистика строится по сессиям движка (`sessions.updated`), отдельного файла агрегатов пока нет.
