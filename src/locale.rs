// UI strings only. User text, track titles, lyrics, notes, and translated text remain untouched.
use std::{borrow::Cow, cell::Cell};
thread_local! {static EN:Cell<bool>=const{Cell::new(false)};}
pub fn set(lang: &str) {
    EN.with(|v| v.set(lang == "en"));
}
pub fn english() -> bool {
    EN.with(Cell::get)
}
fn exact(s: &str) -> Option<&'static str> {
    Some(match s {
        "Названия устройств" => "Device names",
        "Названия устройств ›" => "Device names ›",
        "Значки устройств ›" => "Device icons ›",
        "Настройки Bluetooth" => "Bluetooth settings",
        "Переименование" => "Rename device",
        "Обнаруженное имя" => "Detected name",
        "Своё название" => "Custom name",
        "Сохранить имя" => "Save name",
        "Вернуть исходное" => "Restore original",
        "Выбери устройство · колесо для списка" => {
            "Choose a device · scroll list"
        }
        "Выбери устройство для переименования" => {
            "Choose a device to rename"
        }
        "Подключи устройство и обнови список" => {
            "Connect a device and refresh the list"
        }
        "Обновить список" => "Refresh list",
        "Имена меняются только в IsleCue" => "Names change only in IsleCue",
        "Заряд и тип устройства не меняются" => {
            "Battery data and device type stay unchanged"
        }
        "Имя: до 60 символов" => "Name: up to 60 characters",
        "Не удалось сохранить имя" => "Could not save name",
        "Восстановлено исходное имя" => "Original name restored",
        "Имя сохранено" => "Name saved",

        "Дом" => "Home",
        "Таймер" => "Timer",
        "Система" => "System",
        "Заметки" => "Notes",
        "Заряд" => "Battery",
        "Перевод" => "Translate",
        "Настройки" => "Settings",
        "Выбрать" => "Select",
        "Файл media-diagnostics.txt сохранён рядом с EXE" => {
            "media-diagnostics.txt saved next to EXE"
        }
        "Не удалось сохранить диагностику" => {
            "Could not save diagnostics"
        }
        "Выбери время от 1 секунды до 7 суток." => {
            "Choose 1 second to 7 days."
        }
        "Не удалось сохранить заметки на диск." => {
            "Could not save notes."
        }
        "Время: мин или ММ:СС / ЧЧ:ММ:СС" => "Time: min or MM:SS / HH:MM:SS",
        "Введите текст заметки." => "Enter a note.",
        "Достигнут лимит заметок." => "Note limit reached.",
        "Укажи время в мин или ММ:СС." => "Enter minutes or MM:SS.",
        "Часы" => "Hours",
        "Минуты" => "Minutes",
        "Секунды" => "Seconds",
        "Сек." => "Stopw.",
        "Секундомер" => "Stopwatch",
        "Солнце" => "Sunny",
        "Ясно" => "Clear",
        "ясно" => "Clear",
        "Перем. облачно" => "Partly cloudy",
        "перем. облачность" => "Partly cloudy",
        "Облачно" => "Cloudy",
        "облачно" => "Cloudy",
        "Дождь" => "Rain",
        "дождь" => "Rain",
        "Снег" => "Snow",
        "снег" => "Snow",
        "Туман" => "Fog",
        "туман" => "Fog",
        "Гроза" => "Thunderstorm",
        "гроза" => "Thunderstorm",
        "Ледяной дождь" => "Freezing rain",
        "ледяной дождь" => "Freezing rain",
        "Погода" => "Weather",
        "погода" => "Weather",
        "Санкт-Петербург" => "Saint Petersburg",
        "Ноутбук" => "Laptop",
        "Периферия: заряд не получен" => "No peripheral battery data",
        "Управление музыкой" => "Music controls",
        "Нет активной медиасессии" => "No active media session",
        "Готово" => "Done",
        "Отмена" => "Cancel",
        "Нажми для настройки" => "Click to set time",
        "Минуты или ММ:СС" => "Minutes or MM:SS",
        "Старт" => "Start",
        "Пауза" => "Pause",
        "Продолжить" => "Resume",
        "Сброс" => "Reset",
        "Тишина: вкл." => "Do not disturb: on",
        "Тишина: выкл." => "Do not disturb: off",
        "Прокручивай колесом или перетаскивай цифры" => {
            "Scroll or drag the numbers"
        }
        "Пример: 15 или 0:30" => "Example: 15 or 0:30",
        "Мониторинг системы" => "System monitor",
        "Открой игру для замера FPS" => "Open a game to measure FPS",
        "Ожидаю поток PresentMon" => "Waiting for PresentMon data",
        "PresentMon подключён, жду кадры" => {
            "PresentMon connected, waiting for frames"
        }
        "PresentMon не отдал таблицу FPS" => "PresentMon did not return FPS data",
        "Таблица есть, но кадров активной игры нет" => {
            "No frames from the active game"
        }
        "PresentMon прислал неизвестный формат FPS" => {
            "Unknown PresentMon FPS format"
        }
        "Не найден PresentMon.exe" => "PresentMon.exe not found",
        "Windows не дала доступ к замеру FPS" => {
            "Windows denied access to FPS capture"
        }
        "PresentMon не запустился" => "PresentMon failed to start",
        "PresentMon не прошёл проверку SHA-256" => {
            "PresentMon failed SHA-256 verification"
        }
        "Не удалось проверить модель." => "Could not verify the model.",
        "Не удалось сохранить проверку." => {
            "Could not save verification."
        }
        "Не найдена библиотека ONNX Runtime рядом с островком." => {
            "ONNX Runtime library not found next to IsleCue."
        }
        "Библиотеки ONNX Runtime не прошли проверку SHA-256." => {
            "ONNX Runtime libraries failed SHA-256 verification."
        }
        "Не удалось загрузить ONNX Runtime. Проверь библиотеки Windows VC++." => {
            "Failed to load ONNX Runtime. Check Windows VC++ libraries."
        }
        "Нет decoder_start_token_id." => "Missing decoder_start_token_id.",
        "Нет eos_token_id." => "Missing eos_token_id.",
        "Отменено" => "Cancelled",
        "Слишком длинное слово или фрагмент; разбей текст." => {
            "Text segment is too long. Split the text."
        }
        "Модель не вернула encoder state." => "Model returned no encoder state.",
        "Некорректная форма logits." => "Invalid logits shape.",
        "Пустой результат модели." => "Empty model output.",
        "Модель не выбрала токен." => "Model returned no token.",
        "Нет модели языковой пары." => "Language pair model not found.",
        "Загружаю модель…" => "Loading model…",
        "Перевожу локально…" => "Translating locally…",
        "ЦП" => "CPU",
        "ГП" => "GPU",
        "ОЗУ" => "RAM",
        "нет игры" => "no game",
        "Напиши заметку здесь…" => "Write a note here…",
        "Напомнить через (мин)" => "Remind in (min)",
        "Из буфера" => "From clipboard",
        "Добавить" => "Add",
        "Добавь заметку и при желании время напоминания." => {
            "Add a note and an optional reminder."
        }
        "Пустое время = без напоминания · колесо для списка" => {
            "Empty time = no reminder · scroll list"
        }
        "Подключённые устройства" => "Connected devices",
        "Нет данных" => "No data",
        "Нет доступных сведений о заряде." => {
            "No battery data available."
        }
        "Bluetooth: заряд зависит от режима геймпада и данных Windows." => {
            "Bluetooth battery depends on controller mode and Windows."
        }
        "~ последнее известное или приблизительное значение" => {
            "~ last known or estimated reading"
        }
        "Открыть настройки Bluetooth" => "Open Bluetooth settings",
        "Зарядка" => "Charging",
        "Пусто" => "Empty",
        "Низкий" => "Low",
        "Средний" => "Medium",
        "Высокий" => "High",
        "Кабель" => "Wired",
        "Переводчик" => "Translator",
        "Офлайн · RU ↔ EN" => "Offline · RU ↔ EN",
        "Введи текст или вставь из буфера." => "Type or paste text.",
        "Перевожу…" => "Translating…",
        "Здесь появится перевод" => "Translation will appear here",
        "Очистить" => "Clear",
        "Копировать" => "Copy",
        "Автоперевод при вводе · только локально" => {
            "Instant translation · fully offline"
        }
        "не определена" => "unknown",
        "Автоматическая частота · экономия в простое" => {
            "Adaptive refresh · idle power saving"
        }
        "Бинды" => "Shortcuts",
        "Горячие клавиши" => "Hotkeys",
        "Связь" => "Connections",
        "Telegram и Discord" => "Telegram & Discord",
        "Автоперевод буфера" => "Clipboard translation",
        "Локально · до 500 символов" => "Local · up to 500 chars",
        "Прозрачность" => "Transparency",
        "‹ Назад" => "‹ Back",
        "Показать островок" => "Show island",
        "Показать / скрыть" => "Show / hide",
        "Перевести буфер" => "Translate clipboard",
        "Таймер 25 минут" => "25-minute timer",
        "Выход" => "Exit",
        "Громкость приложения" => "App volume",
        "Запусти музыку" => "Start playback",
        "Windows не вернула аудиосессии" => {
            "Windows returned no audio sessions"
        }
        "Автовыбор" => "Auto select",
        "Сохранить диагностику" => "Save diagnostics",
        "Выбери процесс проигрывателя · колесо для списка" => {
            "Pick the player process · scroll list"
        }
        "Доступ к уведомлениям выключен" => "Notification access off",
        "Отключить доступ" => "Disable access",
        "Разрешить уведомления" => "Allow notifications",
        "Ответить на звонок Discord" => "Answer Discord call",
        "Кликни поле ещё раз для ввода." => {
            "Click the field again to type."
        }
        "Перевожу после паузы…" => "Translating after pause…",
        "Буфер обмена пуст." => "Clipboard is empty.",
        "Таймер завершён" => "Timer finished",
        "Перевод: " => "Translation: ",
        "Напоминание: " => "Reminder: ",
        "Автовыбор включён" => "Auto select enabled",
        "Английский" => "English",
        "Русский" => "Russian",
        "Введи или вставь текст." => "Type or paste text.",
        "Выбери русский или английский язык." => {
            "Choose Russian or English."
        }
        "Оба направления" => "Both directions",
        "В язык Windows" => "To Windows language",
        "Выкл." => "Off",
        "выкл." => "off",
        "Локальный движок не смог завершить перевод." => {
            "Local engine could not complete translation."
        }
        "Модуль заряда: нет новых данных" => {
            "Battery module: no new data"
        }
        "Модуль заряда остановился; сохранены последние значения." => {
            "Battery module stopped; last readings kept."
        }
        "Модуль заряда не поддерживает новый режим." => {
            "Battery module does not support this mode."
        }
        "Модуль заряда не ответил." => "Battery module did not respond.",
        "Старый модуль заряда; обнови batteryhub-json.exe." => {
            "Old battery module; update batteryhub-json.exe."
        }
        "Нет новых данных заряда." => "No new battery readings.",
        "Медиасессия изменилась" => "Media session changed",
        "Перемотка недоступна" => "Seeking unavailable",
        "Плеер не передаёт данные для перемотки" => {
            "Player does not provide seek data"
        }
        "Плеер отклонил команду" => "Player rejected command",
        "Медиасервис Windows недоступен" => {
            "Windows media service unavailable"
        }
        "Включи музыку в приложении" => "Play music in an app",
        "Яндекс Музыка" => "Yandex Music",
        "Яндекс Браузер" => "Yandex Browser",
        "Медиаплеер Windows" => "Windows Media Player",
        "Уведомления отключены" => "Notifications off",
        "Ожидается разрешение Windows…" => "Waiting for Windows permission…",
        "Windows требует регистрацию/пакет MSIX" => {
            "Windows requires MSIX registration"
        }
        "Нет разрешения Windows / требуется MSIX" => {
            "No Windows permission / MSIX required"
        }
        "Уведомления Windows подключены" => "Windows notifications connected",
        "Ошибка чтения уведомлений Windows" => {
            "Windows notification read error"
        }
        "Нет идентификатора пакета Windows" => "No Windows package identity",
        "Автозапуск ›" => "Startup ›",
        "Автозапуск" => "Startup",
        "Запуск вместе с Windows" => "Start with Windows",
        "Выключен" => "Off",
        "Включён" => "On",
        "Проверка…" => "Checking…",
        "Ошибка планировщика" => "Task Scheduler error",
        "Путь изменился" => "Path changed",
        "Не проверен" => "Not checked",
        "Включить" => "Enable",
        "Выключить" => "Disable",
        "Только для текущей учётной записи" => "Current account only",
        "При входе: с правами администратора" => {
            "At sign-in: administrator rights"
        }
        "Проверить состояние" => "Check status",
        "AirPods: ~ оценка BLE; Nearby — устройство рядом" => {
            "AirPods: ~ BLE estimate; Nearby is not verified as yours"
        }
        "Размер и внешний вид" => "Size and appearance",
        "Значки в свернутом островке ›" => "Collapsed device icons ›",
        "Значки устройств" => "Device icons",
        "Мышь" => "Mouse",
        "Наушники" => "Headphones",
        "Геймпад" => "Controller",
        "Только свернутый островок" => "Collapsed island only",
        "Мониторинг и вкладка заряда остаются включёнными" => {
            "Monitoring and battery tab stay enabled"
        }
        "Внешний вид" => "Appearance",
        "Размер и прозрачность" => "Size and transparency",
        "Язык и форматы" => "Language and formats",
        "Островок и игры" => "Island and games",
        "Меняй порядок меню" => "Reorder the menu",
        "Список игр и FPS" => "Games and FPS",
        "Управление и связь" => "Controls and connections",
        "Комбинации клавиш" => "Keyboard shortcuts",
        "Связь и уведомления" => "Connections and notifications",
        "Размер островка" => "Island size",
        "Сбросить размер" => "Reset size",
        "Можно потянуть за нижний угол" => {
            "Drag the bottom corner to resize"
        }
        "Масштаб сохраняется, пропорции не меняются" => {
            "Size is saved and proportions stay fixed"
        }
        "Язык интерфейса" => "Interface language",
        "Формат времени" => "Time format",
        "24 часа" => "24-hour",
        "12 часов" => "12-hour",
        "Температура" => "Temperature",
        "°C  ·  Цельсий" => "°C  ·  Celsius",
        "°F  ·  Фаренгейт" => "°F  ·  Fahrenheit",
        "Форматы применяются сразу" => "Formats apply immediately",
        "Перевод из буфера: Оба направления" => {
            "Clipboard translation: both directions"
        }
        "Перевод из буфера: В язык Windows" => {
            "Clipboard translation: to Windows language"
        }
        "Перевод из буфера: Выкл." => "Clipboard translation: off",
        "Порядок вкладок" => "Tab order",
        "Перемещай вверх / вниз" => "Move up / down",
        "Язык" => "Language",
        "Игровой режим" => "Game mode",
        "Только процесс игры" => "Game process only",
        "Сбросить порядок" => "Reset order",
        "Только активное окно известной игры" => {
            "Recognized game in foreground only"
        }
        "Dota 2, Apex, Fortnite, CS2 и другие игры" => {
            "Dota 2, Apex, Fortnite, CS2 and more"
        }
        "Другие игры можно добавить по имени EXE." => {
            "Add other games by EXE name."
        }
        "Имя игры, например game.exe" => "Game name, e.g. game.exe",
        "Браузеры, лаунчеры и Alt+Tab не активируют режим." => {
            "Browsers, launchers and Alt+Tab do not activate it."
        }
        "Укажи имя файла игры, например game.exe" => {
            "Enter the game EXE name, e.g. game.exe"
        }
        "Лимит списка игр" => "Game list limit",
        "Игра добавлена" => "Game added",
        _ => return None,
    })
}
// Translate only generic system labels; preserve branded models and custom aliases.
pub fn device_label(name: &str) -> Cow<'_, str> {
    if !english() {
        return Cow::Borrowed(name);
    }
    Cow::Borrowed(match name {
        "Ноутбук" => "Laptop",
        "Мышь" | "Компьютерная мышь" => "Mouse",
        "Беспроводная мышь" => "Wireless mouse",
        "HID-совместимая мышь" => "HID-compliant mouse",
        "Наушники" => "Headphones",
        "Беспроводные наушники" => "Wireless headphones",
        "Гарнитура" => "Headset",
        "Беспроводная гарнитура" => "Wireless headset",
        "Геймпад" | "Контроллер" => "Controller",
        "Беспроводной контроллер" => "Wireless Controller",
        "Беспроводной геймпад" => "Wireless gamepad",
        "Клавиатура" => "Keyboard",
        "Беспроводная клавиатура" => "Wireless keyboard",
        "Устройство Bluetooth" => "Bluetooth device",
        "Неизвестное устройство" => "Unknown device",
        _ => name,
    })
}

#[cfg(test)]
#[test]
fn generic_device_labels_follow_ui_language() {
    set("en");
    assert_eq!(device_label("Ноутбук"), "Laptop");
    assert_eq!(
        device_label("Беспроводной контроллер"),
        "Wireless Controller"
    );
    assert_eq!(device_label("LAMZU Atlantis"), "LAMZU Atlantis");
    set("ru");
    assert_eq!(device_label("Ноутбук"), "Ноутбук");
}

pub fn tr(s: &str) -> Cow<'_, str> {
    if !english() {
        return Cow::Borrowed(s);
    }
    if let Some(v) = exact(s) {
        return Cow::Borrowed(v);
    }
    if let Some(pair) = s
        .strip_prefix("Не найдена модель ")
        .and_then(|v| v.strip_suffix(". Запусти Install-TranslationModels.cmd."))
    {
        return Cow::Owned(format!(
            "Model {pair} not found. Run Install-TranslationModels.cmd."
        ));
    }
    if let Some(pair) = s
        .strip_prefix("Модель ")
        .and_then(|v| v.strip_suffix(" повреждена. Запусти Install-TranslationModels.cmd."))
    {
        return Cow::Owned(format!(
            "Model {pair} is damaged. Run Install-TranslationModels.cmd."
        ));
    }
    if let Some(pair) = s.strip_prefix("Проверяю модель ") {
        return Cow::Owned(format!("Verifying model {pair}"));
    }
    if let Some(err) = s.strip_prefix("Ошибка локальной модели: ") {
        return Cow::Owned(format!("Local model error: {err}"));
    }
    // Formatted UI labels only. Prefixes are translated without replacing user-provided content.
    let prefix = [
        ("Экран: ", "Display: "),
        ("Последняя анимация: ", "Last animation: "),
        ("Геймпады: ", "Gamepads: "),
        ("Версия ", "Version "),
        ("Зарегистрировано ", "Registered "),
        ("Источник: ", "Source: "),
        ("Привязано: ", "Bound: "),
        (
            "Модуль заряда не запущен (код ",
            "Battery module not started (code ",
        ),
        ("Таймер ", "Timer "),
    ];
    for (a, b) in prefix {
        if let Some(t) = s.strip_prefix(a) {
            let mut v = format!("{b}{t}");
            for (x, y) in [
                ("  ·  Цель: ", "  ·  Target: "),
                (" Гц", " Hz"),
                (" обновлений/с", " updates/s"),
                ("нет игры", "no game"),
                (" · устройства: ", " · devices: "),
                (" · колесо для списка", " · scroll list"),
                ("/5 сочетаний", "/5 hotkeys"),
                (" минут", " min"),
                ("Яндекс Музыка", "Yandex Music"),
                ("Яндекс Браузер", "Yandex Browser"),
            ] {
                v = v.replace(x, y);
            }
            return Cow::Owned(v);
        }
    }
    if let Some(t) = s.strip_suffix(" мкс") {
        return Cow::Owned(format!("{t} μs"));
    }
    if let Some(t) = s.strip_suffix(" мс") {
        return Cow::Owned(format!("{t} ms"));
    }
    if s.starts_with('~') && s.len() > 1 {
        let t = &s[1..];
        if let Some(x) = exact(t) {
            return Cow::Owned(format!("~{x}"));
        }
    }
    if let Some((weather, city)) = s.split_once(", ") {
        if let Some(w) = exact(weather) {
            return Cow::Owned(format!("{w}, {}", exact(city).unwrap_or(city)));
        }
    }
    Cow::Borrowed(s)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lang_switch() {
        set("en");
        assert_eq!(tr("Дом"), "Home");
        assert_eq!(tr("Дождь, Санкт-Петербург"), "Rain, Saint Petersburg");
        assert_eq!(
            tr("Экран: 240 Гц  ·  Цель: 240 FPS"),
            "Display: 240 Hz  ·  Target: 240 FPS"
        );
        set("ru");
        assert_eq!(tr("Дом"), "Дом");
    }
}

#[cfg(test)]
#[test]
fn fps_and_translation_statuses_are_english() {
    set("en");
    assert_eq!(
        tr("Открой игру для замера FPS"),
        "Open a game to measure FPS"
    );
    assert_eq!(
        tr("Windows не дала доступ к замеру FPS"),
        "Windows denied access to FPS capture"
    );
    assert_eq!(
        tr("Не найдена модель en-ru. Запусти Install-TranslationModels.cmd."),
        "Model en-ru not found. Run Install-TranslationModels.cmd."
    );
    assert_eq!(tr("Проверяю модель ru-en…"), "Verifying model ru-en…");
    set("ru");
    assert_eq!(
        tr("Открой игру для замера FPS"),
        "Открой игру для замера FPS"
    );
}
