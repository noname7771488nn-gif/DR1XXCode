# Что взято из обновления olliEcode Shield Protocol

Источник: `olliEcode-Shield-Protocol-Setup.exe` (сборка 24.12.2026, 334 336 байт; внутри
ZIP-payload из 13 файлов) и более свежая рабочая копия проекта
`Default Project\ollie-shield-protocol` (28.12.2026, добавлены Arcode-раскладка,
`ollie-warp-direct-v2.js`, `egress-bridge.mjs`). Ниже — выжимка полезных данных, по которой
проще воссоздавать интерфейс и поведение в DR1XXCode.

## 1. Темы (Appearance)

Из `tests/harness/index.html` (мок нативного рантайма тем) — 9 тёмных тем, у каждой `bg` и
`accent`:

| id | Название | bg | accent | В DR1XXCode |
| --- | --- | --- | --- | --- |
| `slate` | Slate | `#182026` | `#a5d2dd` | была, цвет приведён к оригиналу |
| `espresso` | Espresso | `#211914` | `#dfbb8b` | была |
| `oxblood` | Oxblood | `#221318` | `#f0a7b8` | была |
| `aurora` | Aurora | `#10101c` | `#b6a4ff` | была, цвет приведён к оригиналу |
| `phosphor` | Phosphor | `#0b160f` | `#91e9a3` | была, цвет приведён к оригиналу |
| `midnight` | Midnight | `#0c1525` | `#8fb8ff` | была, цвет приведён к оригиналу |
| `graphite` | Graphite | `#141517` | `#d4d6dc` | **добавлена** |
| `neon` | Neon | `#170e1e` | `#f6a2e1` | **добавлена** |
| `obsidian` | Obsidian | `#101112` | `#ece5db` | **добавлена** |

Прочее из мока: `on-accent` в тёмной теме `#111218`, `text-base #f5f5f7`,
`text-muted #b9bcc8`, `text-faint #8f93a3`, `border-base #33384a`, `border-strong #4a5066`;
ключ темы в localStorage — `olliecode:theme`, событие — `olliecode:theme-changed`.
Пасхалка: 10 кликов по сапфировой звезде за 9 секунд включают тему **Midnight**
(повторные 10 кликов или смена цвета возвращают предыдущую тему).

## 2. Звёздочка (Star, sounds & motion)

Render-only слой из `payload/out/renderer/ollie-shield-protocol.js`; настройки по умолчанию:

```js
sounds: { enabled: true, ui: true, pet: true, volume: 55, pack: "crystal" }
motion: { enabled: true, style: "balanced", respectReducedMotion: true }
pet:    { enabled: true, color: "sapphire", size: "medium", personality: "playful",
          chattiness: "normal", wanderFrequency: "normal", comments: true,
          eyeTracking: true, colorMoods: true, name: "", seasonal: true,
          snowPile: true, hatAuto: true, eventReactions: true, aiPrompt: "",
          customLines: [] }
```

**Цвета кристалла** (`PET_COLORS`, glow-цвет + подсказка темы `THEME_SUGGESTIONS`):

| id | Название | glow | Подсказка темы |
| --- | --- | --- | --- |
| `sapphire` | Сапфир | `#3a66ff` | — (нейтральный) |
| `ruby` | Рубин | `#ff3d6e` | `oxblood` |
| `diamond` | Алмаз | `#a9c6ff` | `slate` |
| `amethyst` | Аметист | `#a855f7` | `aurora` |
| `gold` | Золото | `#fbbf24` | `espresso` |
| `emerald` | Изумруд | `#2bd98a` | `phosphor` |
| `magenta` | Маджента | `#f45bd6` | `neon` |
| `onyx` | Оникс | `#7f8bc4` | `obsidian` |

В DR1XXCode выбор цвета добавлен в поповер «Звёздочка, звуки и анимация», хранится в
`appearance.json` как `star_color` (сброс возвращает `sapphire`); подсказка темы выводится
тостом при выборе цвета.

Остальные пресеты:

- **Звуковые наборы**: `crystal` (Кристалл), `soft` (Мягкий), `arcade` (Аркада); громкость 0–100.
- **Стили анимации**: `subtle` (Деликатный), `balanced` (Сбалансированный), `playful` (Игривый).
- **Характеры пета**: `playful`, `chill`, `dramatic`, `rude`, `tsundere`.
- **Болтливость**: `quiet` (×0.18), `normal` (×1), `chatty` (×1.75).
- **Частота прогулок**: `off`, `rare` (×2.4 к паузе), `normal` (10–21 / 13–26 / 19–36 с),
  `often` (×0.5).
- **Размеры пета**: `small` 88, `medium` 112, `large` 136 px.
- **Эмоции**: happy, curious, sleepy, excited, joy, anger, offended, sad (+ cold/oops зимой).
- **Язык**: `auto` (русский только если язык приложения русский), `en`, `ru`.

Идеи слоя (для справки, в Rust-версии не реализованы): перетаскивание и бросок звезды,
двойной клик — сальто, авто-прогулка по углам, сезонные эффекты (зима — снег и сугроб,
7–16 февраля — сердечки, 24–31 октября — тыква, 25.12–3.01 — шапка Санты), шалаш из блоков
нижней панели (`version`, `star`, `status`, `theme`, `update`), мастер реплик, экспорт/импорт
JSON, поиск по настройкам, голосовой ввод (только Windows).

## 3. Модели

- **Probe-модель WARP Direct V2** (`ollie-warp-direct-v2.js`):
  `DEFAULT_PROBE_MODEL = { id: "deepseek-v4.1-flash-free", providerID: "opencode", variant: "max" }`.
  `selectProbeModel(sessionModel)` переиспользует модель чата, только если в её `id` есть
  `free` и заданы `id` + `providerID`; иначе возвращает `DEFAULT_PROBE_MODEL`. В DR1XXCode
  это уже так: `warp::probe_model()` в `src/warp.rs`.
- **Модель чата со звёздочкой** — всегда текущая модель пользователя: мост ищет её в
  `/api/session` (поле `model`), иначе берёт `GET /api/model/default`; сессия пересоздаётся
  при смене модели/папки. Бесплатные модели могут думать 30–60 с (таймаут 130 с на запрос,
  150 с жёсткий предел в renderer). Для свежей сессии первым сообщением уходит карточка
  личности (имя, характер, цвет, размер, болтливость, язык, `aiPrompt`).
- **Встроенные бесплатные модели** в DR1XXCode (`worker.rs::BUILTIN_MODELS`) уже включают
  `deepseek-v4.1-flash-free` первой и ещё 8 free-моделей провайдера `opencode`.
- **OpenCode Limits**: `GET /api/experimental/usage/limits` (`?refresh=1` — принудительно);
  ответ нормализуется в `{ ok, signedIn, limited, go: { rolling, weekly, monthly }, budgets }`;
  бюджеты: `name/scope/per/coverage/vendors/models/limit/spent/shared/reached`, ярлыки
  `All spend` / `Each model` / `Each <vendor> model` / `A, B +N more`. Секция Freebuff
  осталась в мосте только для совместимости (IPC `olliecode:shield-protocol-freebuff-limits`).

## 4. Прочие факты

- **Карточки Shield Mode** (Simple view): Automatic (Recommended) / Cloudflare WARP /
  Built-in Backup Shield / Turn Shield Off; в Advanced — X-VPN + Auto Reset, WARP Protocol,
  NoDramaVPN + Auto Reset, WARP Direct, WARP Direct V2 + Auto Reset, OpenCode Limits.
- **Футер**: `v2 beta`, пилюля `ojailbreaks.com` (заменяется на «Звёздочка, звуки и анимация»),
  группа статуса щита, `Appearance`, `Update to v…`.
- **Мост preload v10**: `shieldProtocol.{get, apply, selectXvpn, clearXvpn, xvpnStatus,
  restartXvpn, freebuffLimits, opencodeLimits, openExternal, voiceStart, voiceStop, onVoiceEvent,
  starChat, onStarEvent, dramaStatus, dramaConnect, dramaDisconnect, dramaSetup,
  selectDramaAuto, clearDramaAuto, restartDramaAuto}` (в exe — v9 без dramaAuto-*).
- **IPC-каналы** — префикс `olliecode:shield-protocol-*`; egress-файлы
  `olliecode-egress.json` / `olliecode-egress-state.json` (в Arcode — `arcode-egress.json`
  как `{config, state}`), состояние дополнения — `olliecode-shield-protocol.json`.
- **Arcode Linux** (только в свежих исходниках, не в приложенном exe): раскладка
  `VERSION`, `arcode`, `electron/`, `desktop-pkg/`; сервис без пароля ищется в
  `ai.arcode.desktop*` / `XDG_STATE_HOME` (`service-local.json` / `service.json`);
  переменная `OLLIECODE_APP_KIND=arcode`; freebuff reset — заглушка.
- **Инвентарь ZIP внутри приложенного Setup.exe**: `install.cmd`, `install.ps1`,
  `manifest.sha256`, `README.md`, `uninstall.cmd`, `uninstall.ps1`,
  `payload/vpn-doctor.ps1`, `payload/out/main/{ollie-drama-bridge.ps1, ollie-shield-core.js,
  ollie-shield-protocol.js, ollie-warp-direct.js, ollie-xvpn-bridge.ps1}`,
  `payload/out/renderer/ollie-shield-protocol.js`.
