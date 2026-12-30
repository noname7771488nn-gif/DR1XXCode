# LUMINA — статус слоёв, что реализовано и как проверять

LUMINA — собственный визуальный язык DR1XXCode (вдохновлён свежим olliEcode, но со своим характером):
графит и светлая бумага, мятный акцент, мягкие скругления, стеклянные подсветки, звёздная пыль, плавные
анимации и синтезированные звуки. Версия остаётся **1.1.0**.

## Слои

| # | Слой | Статус | Что сделано |
|---|------|--------|-------------|
| 1 | Foundation | готово | 19 тем: 15 тёмных (включая `OLED`) и 4 светлых (`Porcelain`, `Sakura`, `Arctic`, `Moonlight`); поле `Theme::is_light`; миграция `slate → carbon` по `theme_v2`; `src/sound.rs` |
| 2 | Layout | готово | Левая панель 216 px / рейка 56 px с анимированным сворачиванием, разделы Главная / Агенты / Статистика / Навыки, история чатов (с раскладкой под рейку и панель), статусы движка и WARP V2, «Оформление»; в футере — профиль (локальный) и счётчик «Потрачено токенов» (реальные данные `/api/experimental/session/stats`), компактный в рейке |
| 3 | Lumina | готово | Hero-экран: кольцо 300–420 частиц (золотое сечение, эллипс 0.80, волны, пыль, отталкивание/подсветка курсором), 4-лучевые искры, компаньон в центре орбиты (или векторная эмблема `paint_lumina_star`, если звёздочка выключена), созвездия-нити и падающая звезда (Star 2.0) |
| 4 | Sound | готово | 6 наборов (`crystal`, `velvet`, `bubble`, `digital`, `mechanical`, `arcade`), 15 интерфейсных cue (`Launch/NewChat/Send/Done/Receive/Toggle/Open/Close/Error/Theme/Star/Click/Preview/Fly/Land`) + 6 мотивов питомца, WAV 44.1 кГц mono 16 бит, `CUE_VERSION = 3` (пентатоника C5–C6, raised-cosine attack/release, эхо-хвост в 2 тапа, peak-safe нормализация без клиппинга), кэш, `prewarm()`, `PlaySoundW` |
| 5 | Motion | готово | Сворачивание/разворачивание сайдбара с cross-fade, fade+slide страниц и смены чата (staggered-каскад реплик), bloom hero-экрана, fade+slide модалок (Оформление, WARP/Shield, Звёздочка, модель-пикер, командная палитра, сайдбар-дровер, поповеры), hover-переходы, перелёт звёздочки hero ⇄ угол, `motion_factor`/`motion_style` (`subtle`/`balanced`/`playful`), полное уважение `prefs.motion` |
| 6 | Chat | готово | Мягкое свечение композера, каскадное появление реплик (fade + slide-up, только новые), адаптивные под светлые темы карточки ошибок, блоки кода, строки инструментов/размышлений, пузырь пользователя с чипами прикреплённых файлов, вложения в композере (картинка из буфера с превью 56×56, drag&drop файлов с оверлеем, до 8 штук, крестик удаления), микрофон — тихая встроенная кнопка слева от отправки, тёмный тост |
| 7 | Personalization | готово | Модалка «Оформление» с 19 палитрами (тёмные, светлые, OLED) и превью на токенах темы; `Sfx::Theme` при выборе; «Звёздочка» (вкладки Звёздочка / Звуки / Анимация), живой предпросмотр; **свой цвет кристалла** — палитра 12 HEX-пресетов и поле HEX, HSV-сдвиг от базового тона с мягкими ограничениями насыщенности/яркости |
| 8 | Features | готово | **Командная палитра** `Ctrl+K` / `Ctrl+P` (и кнопка поиска в шапке): команды + поиск по чатам, `↑/↓/Enter/Esc`, звуки, анимация; кнопка «Сменить тему» в палитре. **Свои OpenAI-совместимые провайдеры** через «+» в пикере моделей: Base URL, API-ключ, «Загрузить модели» (`GET /models`), ручные id, запись в `opencode.json` с бэкапом и перезагрузкой движка, удаление двойным нажатием. **Вложения**: Ctrl+V текста и картинок, drag&drop файлов, отправка inline data-URL в `/prompt` |
| 9 | Polish | готово | Светлая адаптация всех поверхностей, доводка hero-звезды, пузырь питомца и искры-салют по клику, ESC закрывает поповеры, модалка закрывает конкурирующие поповеры; тихий хром: футер без маркетинговых пилюль, верхняя полоса без декоративных пилюль аккаунтов, пикер моделей на токенах активной темы и по высоте содержимого, питомец не заходит на футер, а его облачко обходит композер |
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
  плавным появлением/затуханием; `composer_rect` (экранный прямоугольник формы композера, запоминается в
  `render_composer`, в начале кадра сбрасывается в `Rect::NOTHING`) — если питомец пересекает композер, он
  поднимается над ним (и при блуждании, и при перетаскивании); `min_x = left + ширина сайдбара + 8`,
  `min_y = top + 44 + 8`, `max_y = bottom − 49 − size − 8` — звезда живёт только в рабочей области и никогда
  не заходит на сайдбар/рейку, верхнюю полосу вкладок и 49-пиксельный футер.
- **Свой цвет кристалла.** `star_color_tint_c(color_id, custom_hex)` — для пресетов фиксированные (mul, contrast);
  для `custom` — hue из HEX, `sat_mul = if s < 0.12 { 0.35 } else { (s / 0.86).clamp(0.28, 1.30) }`,
  `bright = if s < 0.20 { (v / 0.92 * 1.05).clamp(0.80, 1.20) } else { (v / 0.95).clamp(0.62, 1.15) }`, contrast 1.02;
  HSV-сдвиг от базового тона 237°. Дефолт `#22d3ee`, палитра 12 HEX-пресетов; `star_custom_color` хранится в `appearance.json`.
- **Вложения.** В `App::ui` `Event::PasteImage` вынимается из `raw_input.events` (`ctx.input_mut`) и превращается в
  `Attachment` с превью-текстурой (`thumbnail_rgba` 128 px → `ColorImage::from_rgba_unmultiplied` → `load_texture`);
  `raw.dropped_files` (trait `DroppedFile::path()`) читаются через `paste::read_file`; при `nav_page != Home` —
  переключение на Главную; диалог провайдера/модалки блокируют вложения. В `render_composer` — полоса чипов 56×56
  (картинка или бейдж `PNG/TXT/…`, крестик на hover, тултип «имя · размер»), `can_send` учитывает вложения; при
  перетаскивании файлов поверх окна — оверлей «Отпустите, чтобы прикрепить файл». В `submit_prompt` — `files` как
  `{uri, name, description}`, очистка `attachments`; `Turn.user_files` заполняется из `files[].name` в `build_turns`,
  чипы рисуются под текстом пузыря.
- **Диалог провайдера.** `render_provider_modal` (стиль `render_appearance_modal`: backdrop `Order::Middle` +
  `Area` `Order::Foreground` `CENTER_CENTER`, `provider_anim`): поля «Название», «Base URL», «API key» (пароль + глаз),
  «Загрузить модели» (поток + `mpsc`-приёмник, `try_recv` + `request_repaint_after(90ms)`), чек-лист моделей,
  ручные id, чипы подключённых провайдеров (двойное нажатие → `Cmd::RemoveProvider`), футер «Отмена» / «Подключить».
  Открывается кнопкой «+» в шапке пикера моделей (`open_provider_dialog`), закрывает пикер; после успеха
  `Evt::ProviderResult` закрывает диалог, показывает тост и заново открывает пикер с новыми моделями.
- **Тихий хром.** Верхняя полоса без декоративных пилюль Qoder/Freebuff: вкладки → «+» → разделитель → оконные
  кнопки. Футер: бренд, иконка «О программе» (`Icon::Info`), «Звёздочка», иконка чата со звёздочкой,
  группа WARP («WARP V2 / WARP Direct / WARP выкл. / Меняю IP…», «IP скрыт / IP / нет IP»), «Оформление | тема».
  Пикер моделей — на токенах активной темы, высота по содержимому (clamp 220–584), радиус 16, `popover_shadow`.
  Композер: микрофон встроен слева от кнопки отправки, «Auto JB» переименован в «Авто».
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
- `CUE_VERSION = 3`: кэш `%APPDATA%\DR1XXCode\sounds\<pack>-v3-<vol>\<cue>.wav` пересоздаётся с новыми cue.
- Звуки v3: пентатоника C5–C6 (523–1568 Гц); у каждого набора свой `Profile` — корневой коэффициент, набор гармоник `partials/ratios` (Crystal слегка негармонический: 3.01 / 4.2; Velvet — почти чистый тон; Bubble — короткие «капли» с восходящим chirp 1.42; Digital — нечётные партиалы; Mechanical — шумовой щелчок 0.42 + тон; Arcade — яркие гармоники и высокий корень), glide, decay, attack_ms, эхо `echo_ms/echo_mix`; raised-cosine attack/release (без щелчков на краях), эхо-хвост в 2 тапа, peak-safe нормализация (без клиппинга) и DC-фильтр.
- `prewarm()` в фоновом потоке; `play(...)`/`play_pet(...)` с throttle; на не-Windows — тихий no-op.

### `src/paste.rs`

- `PastedFile { name, mime, data_url, preview_rgba: Option<(u32, u32, Vec<u8>)>, size_bytes }`; `is_image()`, `file_badge(name)`, `fmt_size(bytes)`.
- `from_color_image(&ColorImage, name)` — берёт пиксели из `egui::Event::PasteImage` (egui-winit 0.38 при включённой фиче `clipboard` сам читает буфер: текст → `Event::Paste`, картинка без текста → `Event::PasteImage`), кодирует PNG и собирает `data:image/png;base64,...`.
- `read_file(path)` — PNG/JPEG декодируются через `image` (превью), остальные файлы читаются как data-URL (mime по расширению), лимит 24 МБ; `thumbnail_rgba` — box-даунскейл до 128 px для миниатюры в композере.

### `src/provider.rs`

- `config_path()` — `OPENCODE_CONFIG` → `XDG_CONFIG_HOME/opencode/opencode.json` → `HOME`/`USERPROFILE`/`.config/opencode/opencode.json` (та же логика, что у движка).
- `normalize_base_url` срезает хвостовые `/chat/completions`, `/completions`, `/responses` и `/`; `valid_base_url` требует `http(s)://`.
- `add_provider(name, base_url, api_key, models)` → id-слаг, бэкап `opencode.json.bak-dr1xx-<ms>`, pretty-JSON с `\n`, сохраняет все остальные ключи, дописывает `providers.<id>` с `package = @opencode/ai/providers/openai-compatible`, `settings.baseURL/apiKey` и `models.<id>.name`; пустой ключ не пишется.
- `remove_provider(id)` удаляет только этот провайдер; `list_custom()` возвращает подключённые вручную (для чипов в диалоге).
- `fetch_models(base_url, api_key)` — blocking reqwest, таймауты 7/18 с, `Authorization: Bearer`, при 404 пробует `{base}/v1/models`, разбирает `data[]` / `models[]` / массив / объект id→name, человеческие ошибки (401, таймаут, DNS).
- `parse_manual_models` — id через запятую/перенос строки, trim, dedup.

### `src/worker.rs` (новое)

- `Cmd::SendPrompt { sid, model, text, files }` → `api.prompt_with_files` (`POST /api/session/{id}/prompt` с `files: [{uri, name, description}]`); пустой текст разрешён, если есть вложения; после отправки — тост «Запрос с вложениями отправлен.»
- `Cmd::AddProvider` / `Cmd::RemoveProvider` → правка конфига, `api.reload_locations()`, `models_reload_until = now + 10s`; тик `Refresh` каждые 650 мс перечитывает каталог до истечения окна, `Evt::Models` эмитится только при изменении сигнатуры каталога; результат — `Evt::ProviderResult { ok, message }`.
- `Cmd::Refresh` также обновляет статистику токенов (`/api/experimental/session/stats?from=0&tools=none`) → `Evt::Stats`.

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
- каскад реплик при открытии чата, ESC закрывает чат со звёздочкой, модалки закрывают поповеры;
- вставка: Ctrl+V текста в композер; Ctrl+V картинки из буфера (PowerShell `Clipboard::SetImage`) → чип-превью 56×56 → отправка → чип `image-1.png` в пузыре; drag&drop файлов;
- провайдер (изолированный `XDG_CONFIG_HOME`, mock-сервер `/v1/models` + `/v1/chat/completions`): «+» → диалог → «Загрузить модели» (3 модели) → «Подключить» → `opencode.json` c `baseURL` без `/chat/completions`, бэкап `opencode.json.bak-dr1xx-*` → модели в пикере → выбор `mock-gpt-4o` → ответ в чате (стриминг SSE), счётчик токенов 21; удаление двойным нажатием → `providers: {}`, модели исчезают, выбор откатывается на первую модель;
- звуки v3: `wavcheck.py` — пик ≤ 0.17, RMS 0.017–0.034, DC ≈ 0, края 0.0000, клипов 0, максимальный скачок ≤ 0.032.

## Известные ограничения

- Звуки реально воспроизводятся только на Windows (`winmm::PlaySoundW`); на Linux/macOS — no-op.
- В «Агентах» реально работает режим Build; Plan / Orchestrator / Reviewer — визуальные заглушки.
- Позиция питомца в углу — пользовательская (`star_x`, `star_y` в `appearance.json`); её можно перетащить.
- Статистика строится по сессиям движка (`sessions.updated`), отдельного файла агрегатов пока нет.
