# LEVIATHAN Island

**Динамический остров для Windows 10 и 11.** Плеер, запись экрана с мгновенным повтором, скриншоты, голосовой перевод, буфер обмена и чат с ИИ в одной панели сверху экрана.

[Скачать](../../releases/latest) · [Как пользоваться](#как-пользоваться) · [Проверить файл](#скачать-и-проверить) · [English](#english)

![Главная вкладка](docs/home.png)

> [!NOTE]
> Программа написана на Rust, без браузера внутри. В покое занимает около 70 МБ памяти и почти не нагружает процессор. Во время записи и распознавания речи нагрузка выше.

## Что умеет

| Раздел | Функции |
|---|---|
| **Остров** | Маленькая полоска сверху: часы, погода, текущий трек, таймер записи, уведомления. Раскрывается в панель, сворачивается сама |
| **Музыка** | Spotify, YouTube в браузере и другие плееры, которые видит Windows. Обложка, перемотка, тексты песен, громкость каждой программы, выбор устройства звука |
| **Снимки** | Область, весь экран, GIF области, текст с экрана, QR-код, пипетка |
| **Запись экрана** | 30, 60 или 120 кадров, 720p, 1080p или размер экрана, три уровня качества, звук компьютера и микрофон |
| **Мгновенный повтор** | Держит в запасе последние 30 секунд, 1, 3 или 5 минут и сохраняет их по клавише |
| **Перевод** | Говоришь, программа распознаёт речь на твоём компьютере и переводит на один из 12 языков. Перевод сразу копируется |
| **Буфер обмена** | История до 60 записей, поиск, закрепление, вставка чистым текстом, правка текста через ИИ |
| **Чат с ИИ** | Groq, OpenRouter, Claude, ChatGPT или DeepSeek на выбор. ChatGPT умеет работать по подписке Plus или Pro, остальным нужен свой ключ |
| **Заметки** | Несколько страниц, сохраняются сами |
| **Погода** | Сейчас, по часам и на неделю |
| **Система** | Процессор, видеокарта, память, температура, самые тяжёлые программы |
| **VPN** | Бесплатный Cloudflare WARP в одно нажатие или другая страна через VPN Gate |
| **Claude Code** | Запросы разрешений всплывают на острове с кнопками |

![Остров в свёрнутом виде](docs/pill.png)

## Как пользоваться

### Установка

1. Скачай `LEVIATHAN-Island-Setup.exe` со страницы [Releases](../../releases/latest).
2. Запусти. Если Windows пишет «Неизвестный издатель», сначала [проверь файл](#скачать-и-проверить), потом нажми «Подробнее» → «Выполнить в любом случае». У программы нет платной цифровой подписи.
3. Отметь, что поставить. Модель русской и английской речи для перевода (167 МБ) скачается сама. Датчик температуры и VPN по желанию, для них Windows может спросить права администратора.

### Первые шаги

- **Открыть панель:** нажми на остров сверху или Ctrl+Shift+F9.
- **Свернуть:** убери мышку с панели. Булавка слева внизу держит её открытой.
- **Лишние кнопки:** «Настроить кнопки» на главной. Там же прячутся разделы слева. Пипетка и GIF сначала выключены.
- **Город для погоды:** вкладка «Погода».
- **Не видно в игре:** остров прячется на полном экране. Это отключается в настройках.
- **Не видно на стриме:** остров можно скрыть от OBS, Discord и скриншотов, тоже в настройках. Во время игры скрытие снимается, см. ниже.

![Выбор кнопок и разделов](docs/customise.png)

### Игры и античиты

Остров не открывает процесс игры, не читает её память и не нажимает за тебя кнопки. Но гарантии, что ни один античит не придерётся, дать нельзя: правила у каждой игры свои.

Когда идёт игра, остров сам:

- **перестаёт скрываться от записи**: читы прячутся так же. Если откроешь остров в игре, его увидят на стриме;
- **закрывает чат с ИИ и правку текста**: некоторые игры не советуют держать ИИ рядом. Перевод без ключа DeepL идёт через MyMemory.

Закроешь игру, и всё вернётся. Оставить что-то включённым можно в настройках: «Скрывать от записи в играх» и «Чат с ИИ в играх». В обычном окне узнаются игры на известных движках (Unreal, Unity, Source, SDL и другие), остальные только на весь экран. До запуска игры скрытие ещё включено, поэтому для полного спокойствия выключи «Не показывать на стриме и записи» совсем.

### Запись и повтор

1. В настройках выбери кадры, размер и качество. Там же включается микрофон.
2. Запись начинается и останавливается по Ctrl+Shift+F7.
3. Для повтора включи плитку «Повтор» на главной. Когда случится что-то интересное, нажми Ctrl+Shift+F6.

Видео и снимки лежат в папке «Изображения\LEVIATHAN Island».

### Голосовой перевод

1. На вкладке «Перевод» выбери язык.
2. Нажми Ctrl+Shift+F8, скажи фразу, нажми ещё раз.
3. Перевод уже скопирован, вставляй его через Ctrl+V.

Русскую и английскую речь распознаёт модель GigaAM v4, она точнее на разговорных фразах. Говоришь на другом языке: нажми «Речь: рус и англ», и остров переключится на Whisper, он определяет язык сам. Модель для него (190 МБ) скачивается отдельно.

**Микрофон** выбирается там же, над полем «Ты сказал». Если тебя плохо слышно или слишком громко, остров напишет об этом прямо во время записи.

![Вкладка перевода](docs/translate.png)

### VPN

- **WARP:** вкладка «VPN» → «Включить WARP». В первый раз остров сам поставит программу Cloudflare, Windows спросит разрешение. Аккаунт не нужен, лимита трафика нет. Страну WARP обычно не меняет.
- **Другая страна:** на той же вкладке нажми на страну. Остров переберёт серверы [VPN Gate](https://www.vpngate.net/en/) и проверит, что интернет идёт через выбранный. Ставить ничего не нужно, список стран всё время меняется.
- **Плитка «VPN» на главной** включает то же, что в прошлый раз.

> [!WARNING]
> Серверы VPN Gate держат добровольцы. Логи подключений хранятся от трёх месяцев. Не вводи через них пароли и не заходи в банк.

Если сервер пропал, остров ищет другой в той же стране. Пока он ищет, интернет идёт напрямую. При выходе из острова подключение к VPN Gate закрывается.

### Выбор ИИ

Кнопки сверху на вкладке «Чат с ИИ». Подключить можно всех сразу и переключаться, входы и ключи запоминаются.

| ИИ | Сколько стоит | Что нужно |
|---|---|---|
| Groq | Бесплатно, около 100 вопросов в день | Ключ, карта не нужна |
| OpenRouter | Бесплатно, 50 вопросов в день. Бесплатные модели могут учиться на вопросах | Ключ, карта не нужна |
| ChatGPT | По подписке Plus или Pro расходуется её лимит | Кнопка «Продолжить с ChatGPT» |
| ChatGPT | По ключу оплата с баланса OpenAI | Ключ |
| Claude | Оплата с баланса Anthropic, подписка не подходит | Ключ |
| DeepSeek | Оплата с баланса DeepSeek | Ключ |

Бесплатные лимиты задают сами сервисы и могут их поменять. Некоторые сервисы работают не во всех странах. При смене ИИ новый видит начало разговора.

### Ключи

Программа работает и без ключей: тогда переводит MyMemory, а чат и правка текста выключены.

1. Нажми «Где взять ключ» на вкладке «Перевод» или «Чат с ИИ».
2. На открывшемся сайте войди в свой аккаунт, создай ключ и нажми «Копировать».
3. Остров сам заметит ключ, проверит его и сохранит.

У DeepL API есть бесплатный тариф.

### Клавиши

Любое сочетание меняется в разделе «Настройки» → «Клавиши». Стандартные:

| Клавиши | Действие |
|---|---|
| Ctrl+Shift+F6 | Сохранить повтор |
| Ctrl+Shift+F7 | Начать и остановить запись |
| Ctrl+Shift+F8 | Голосовой перевод |
| Ctrl+Shift+F9 | Открыть или закрыть остров |
| Ctrl+Shift+F10 | Снимок области |
| Ctrl+Shift+F11 | Текст с экрана |
| Ctrl+Shift+F12 | Пипетка |

### Обновление и удаление

Новые версии остров находит сам, обновить можно в настройках. Удаляется он как обычная программа: «Параметры» → «Приложения».

## Ограничения

- Игровой сленг распознаётся лучше, чем раньше, но не идеально. Слова можно поправить руками и нажать «Перевести».
- Температуру, вентилятор и потребление видеокарт AMD и Intel отдаёт их драйвер, поэтому у части карт этих цифр нет.
- Повтор и запись в 60 и 120 кадров требуют захвата через видеокарту. Без него запись идёт до 30 кадров, а повтор недоступен.
- WARP и VPN Gate могут не работать там, где их блокируют. Скорость VPN Gate зависит от сервера.
- Если провайдер даёт IPv6, через VPN Gate он идёт мимо, и часть сайтов видит настоящую страну. Остров об этом предупредит.
- Тексты есть не для всех песен, для роликов YouTube они находятся редко.

## Скачать и проверить

Скачивай программу **только** со страницы [Releases](../../releases/latest).

> [!IMPORTANT]
> **Перед запуском сверь SHA-256.** Если в файле изменён хотя бы один байт, отпечаток будет другим.

**SHA-256 файла `LEVIATHAN-Island-Setup.exe`, версия <!--ver-->2.7.0<!--/ver-->:**

<code><!--sha-->1ee24f83c10c4db7b23197743f2df06322e7976d0eeaf134941975d9554c7a9d<!--/sha--></code>

1. Открой папку, куда скачался файл.
2. Зажми **Shift**, нажми правой кнопкой по пустому месту и выбери **«Открыть в терминале»** или «Открыть окно PowerShell здесь».
3. Вставь команду и нажми Enter:

   ```powershell
   Get-FileHash .\LEVIATHAN-Island-Setup.exe
   ```

4. Сравни строку **Hash** с отпечатком выше. Большие и маленькие буквы не важны.

✅ Совпало: это оригинальный файл.

❌ Не совпало: файл повреждён, изменён или это другая версия. Не запускай его и скачай заново.

## Что уходит в интернет

| Что | Куда |
|---|---|
| Город | Open-Meteo |
| Название трека, если включены тексты песен | LRCLIB |
| Текст для перевода | DeepL, а без его ключа выбранный ИИ или MyMemory |
| Вопросы в чат и текст для правки | Только сервису, который ты выбрал |
| Проверка обновлений | GitHub |
| Список серверов и проверка, что VPN работает | VPN Gate и Cloudflare |

Голос, снимки, записи, заметки и история буфера остаются на компьютере. Ключи зашифрованы средствами Windows.

## Обратная связь

Ошибки и идеи пиши в [Issues](../../issues). К ошибке приложи скриншот и файл `log.txt` из папки `%LOCALAPPDATA%\LEVIATHAN Island`.

Автор: **KASSIDY** · [Twitch](https://twitch.tv/kassidyTV) · [YouTube](https://youtube.com/@kassidyTTV) · [TikTok](https://tiktok.com/@kassidyTV) · [Telegram](https://t.me/kassidytv)

## Лицензия

Программа бесплатна для личного использования, в том числе на стримах и в видео. Распространять изменённые версии, перевыкладывать и продавать её без разрешения автора нельзя. Полный текст в [LICENSE.txt](LICENSE.txt), сторонние компоненты в [THIRD-PARTY.txt](THIRD-PARTY.txt).

<details>
<summary>Сборка из исходников</summary>

```
cargo build --release
makensis /INPUTCHARSET UTF8 installer\island.nsi
```

</details>

---

# English

**A dynamic island for Windows 10 and 11.** Media player, screen recording with instant replay, screenshots, voice translation, clipboard history and AI chat in one panel at the top of your screen.

[Download](../../releases/latest) · [How to use](#how-to-use) · [Verify the file](#download-and-verify)

> [!NOTE]
> The interface is currently in Russian only. Russian labels are given in brackets below so you can find your way around.
>
> The program is written in Rust with no browser inside. When idle it uses about 70 MB of memory and almost no CPU. Recording and speech recognition use more.

## Features

| Section | What it does |
|---|---|
| **Island** | A small bar at the top: clock, weather, current track, recording timer, notifications. Expands into a panel and collapses by itself |
| **Music** («Музыка») | Spotify, YouTube in a browser and other players that Windows can see. Cover art, seeking, lyrics, per-app volume, audio device selection |
| **Captures** | Area, full screen, area GIF, text from screen, QR code, colour picker |
| **Screen recording** («Запись экрана») | 30, 60 or 120 fps, 720p, 1080p or native size, three quality levels, system sound and microphone |
| **Instant replay** («Повтор») | Keeps the last 30 seconds, 1, 3 or 5 minutes ready and saves them with a hotkey |
| **Translation** («Перевод») | Speak, and the program recognises your speech on your own PC and translates it into one of 12 languages. The result is copied automatically |
| **Clipboard** («Буфер») | History of up to 60 items, search, pinning, plain text, AI text editing |
| **AI chat** («Чат с ИИ») | Groq, OpenRouter, Claude, ChatGPT or DeepSeek, your choice. ChatGPT can use a Plus or Pro plan, the others need your own key |
| **Notes** («Заметки») | Several pages, saved automatically |
| **Weather** («Погода») | Now, hourly and for the week |
| **System** («Система») | CPU, GPU, memory, temperature, heaviest apps |
| **VPN** | Free Cloudflare WARP in one click, or another country through VPN Gate |
| **Claude Code** | Permission requests pop up on the island with buttons |

![System tab](docs/system.png)

## How to use

### Installation

1. Download `LEVIATHAN-Island-Setup.exe` from [Releases](../../releases/latest).
2. Run it. If Windows warns about an unknown publisher, [verify the file](#download-and-verify) first, then click "More info" → "Run anyway". The program has no paid code-signing certificate.
3. Choose what to install. The Russian and English speech model for translation (167 MB) downloads by itself. The temperature sensor and VPN are optional, and Windows may ask for administrator rights for them.

### First steps

- **Open the panel:** click the island at the top or press Ctrl+Shift+F9.
- **Collapse it:** move the mouse away. The pin at the bottom left keeps it open.
- **Buttons you do not need:** «Настроить кнопки» (customise buttons) on the home tab. You can hide sections on the left there too. The colour picker and GIF are off at first.
- **City for the weather:** the Weather tab («Погода»).
- **Hidden in games:** the island hides in full screen. You can turn this off in Settings («Настройки»).
- **Hidden on stream:** the island can be hidden from OBS, Discord and screenshots, also in Settings. This is lifted while a game is running, see below.

### Games and anti-cheats

The island does not open the game process, read its memory or press keys for you. Still, no one can promise that every anti-cheat will be fine with it: each game has its own rules.

While a game is running, the island by itself:

- **stops hiding from capture**, because cheats hide the same way. If you open the island in a game, viewers will see it on stream;
- **closes the AI chat and text editing**, because some games advise against running AI next to them. Without a DeepL key, translation goes through MyMemory.

Close the game and everything comes back. You can keep either one on in Settings: «Скрывать от записи в играх» (hide from capture in games) and «Чат с ИИ в играх» (AI chat in games). In a regular window, games on known engines (Unreal, Unity, Source, SDL and others) are detected, the rest only in full screen. Hiding is still on before the game starts, so to be extra safe turn off «Не показывать на стриме и записи» (hide on stream) altogether.

### Recording and replay

1. Choose frame rate, size and quality in Settings. The microphone is switched on there too.
2. Press Ctrl+Shift+F7 to start and stop recording.
3. For replay, turn on the «Повтор» tile on the home tab. When something worth keeping happens, press Ctrl+Shift+F6.

Videos and screenshots are saved to `Pictures\LEVIATHAN Island`.

### Voice translation

1. Pick a language on the Translation tab.
2. Press Ctrl+Shift+F8, say a phrase, press it again.
3. The translation is already copied, paste it with Ctrl+V.

Russian and English speech is recognised by the GigaAM v4 model, which is more accurate on casual phrases. If you speak another language, click «Речь: рус и англ» (speech: Russian and English) and the island switches to Whisper, which detects the language itself. Its model (190 MB) is downloaded separately.

**The microphone** is chosen in the same place, above the «Ты сказал» field. If you are too quiet or too loud, the island tells you while you are recording.

### VPN

- **WARP:** the VPN tab → «Включить WARP» (turn on WARP). The first time, the island installs the Cloudflare app by itself and Windows asks for permission. No account, no data limit. WARP usually does not change your country.
- **Another country** («Другая страна»): click a country on the same tab. The island goes through [VPN Gate](https://www.vpngate.net/en/) servers and checks that your traffic really goes through the chosen one. Nothing to install, and the list of countries keeps changing.
- **The VPN tile on the home tab** turns on whatever you used last time.

> [!WARNING]
> VPN Gate servers are run by volunteers. Connection logs are kept for three months or more. Do not enter passwords or use online banking through them.

If a server disappears, the island looks for another one in the same country. While it is looking, your traffic goes directly. When you quit the island, the VPN Gate connection is closed.

### Choosing the AI

Use the buttons at the top of the AI chat tab. You can connect all of them and switch at any time, sign-ins and keys are remembered.

| AI | Price | What you need |
|---|---|---|
| Groq | Free, about 100 questions a day | A key, no card |
| OpenRouter | Free, 50 questions a day. Free models may train on your questions | A key, no card |
| ChatGPT | With Plus or Pro, it uses your plan limit | The «Продолжить с ChatGPT» (Continue with ChatGPT) button |
| ChatGPT | With a key, paid from your OpenAI balance | A key |
| Claude | Paid from your Anthropic balance, a subscription does not work here | A key |
| DeepSeek | Paid from your DeepSeek balance | A key |

Free limits are set by the services and may change. Some services are not available in every country. When you switch, the new AI sees the conversation so far.

### Keys

The program works without keys: MyMemory does the translation, while chat and text editing stay off.

1. Click «Где взять ключ» (get a key) on the Translation or AI chat tab.
2. On the site that opens, sign in to your account, create a key and click Copy.
3. The island notices the key, checks it and saves it.

DeepL API has a free plan.

### Hotkeys

Every shortcut can be changed in Settings → «Клавиши». Defaults:

| Keys | Action |
|---|---|
| Ctrl+Shift+F6 | Save replay |
| Ctrl+Shift+F7 | Start and stop recording |
| Ctrl+Shift+F8 | Voice translation |
| Ctrl+Shift+F9 | Open or close the island |
| Ctrl+Shift+F10 | Capture an area |
| Ctrl+Shift+F11 | Text from screen |
| Ctrl+Shift+F12 | Colour picker |

### Updating and removing

The island finds new versions by itself, and you can update in Settings. Remove it like any other program: Windows Settings → Apps.

## Limitations

- Gaming slang is recognised better than before but not perfectly. You can fix the text by hand and click «Перевести» (translate).
- Temperature, fan and power of AMD and Intel cards come from their drivers, so some cards do not report them.
- Replay and recording at 60 and 120 fps need screen capture through the graphics card. Without it, recording runs at up to 30 fps and replay is unavailable.
- WARP and VPN Gate may not work where they are blocked. VPN Gate speed depends on the server.
- If your provider uses IPv6, it bypasses VPN Gate and some sites see your real country. The island warns you about this.
- Lyrics are not available for every song and are rarely found for YouTube videos.

## Download and verify

Download the program **only** from [Releases](../../releases/latest).

> [!IMPORTANT]
> **Check the SHA-256 before running the file.** If even one byte has changed, the fingerprint will be different.

**SHA-256 of `LEVIATHAN-Island-Setup.exe`, version <!--ver-->2.7.0<!--/ver-->:**

<code><!--sha-->1ee24f83c10c4db7b23197743f2df06322e7976d0eeaf134941975d9554c7a9d<!--/sha--></code>

1. Open the folder with the downloaded file.
2. Hold **Shift**, right-click an empty space and choose **"Open in Terminal"** or "Open PowerShell window here".
3. Paste the command and press Enter:

   ```powershell
   Get-FileHash .\LEVIATHAN-Island-Setup.exe
   ```

4. Compare the **Hash** line with the fingerprint above. Letter case does not matter.

✅ It matches: the file is original.

❌ It does not match: the file is damaged, altered or a different version. Do not run it, download it again.

## What goes online

| What | Where |
|---|---|
| Your city | Open-Meteo |
| Track title, if lyrics are on | LRCLIB |
| Text to translate | DeepL, or the chosen AI or MyMemory if there is no DeepL key |
| Chat questions and text to edit | Only the service you chose |
| Update checks | GitHub |
| Server list and the check that VPN works | VPN Gate and Cloudflare |

Your voice, screenshots, recordings, notes and clipboard history stay on your computer. Keys are encrypted by Windows.

## Feedback

Report bugs and share ideas in [Issues](../../issues). For a bug, attach a screenshot and `log.txt` from `%LOCALAPPDATA%\LEVIATHAN Island`.

Author: **KASSIDY** · [Twitch](https://twitch.tv/kassidyTV) · [YouTube](https://youtube.com/@kassidyTTV) · [TikTok](https://tiktok.com/@kassidyTV) · [Telegram](https://t.me/kassidytv)

## License

The program is free for personal use, including on streams and in videos. Distributing modified versions, re-uploading or selling it without the author's permission is not allowed. Full text: [LICENSE.txt](LICENSE.txt), third-party components: [THIRD-PARTY.txt](THIRD-PARTY.txt).
