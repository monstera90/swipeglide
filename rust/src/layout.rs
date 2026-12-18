// Версия: 2.4 (18.12)
//! Раскладки клавиатуры.

/// Язык раскладки. Код (`code`) общий с Kotlin: 0 — русский, 1 — English.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

impl Lang {
    /// Порядок переключения свайпом по пробелу.
    pub const ALL: [Lang; 2] = [Lang::Ru, Lang::En];

    pub fn code(self) -> i32 {
        match self {
            Lang::Ru => 0,
            Lang::En => 1,
        }
    }

    /// Неизвестный код — русский (основной язык).
    pub fn from_code(code: i32) -> Lang {
        if code == 1 {
            Lang::En
        } else {
            Lang::Ru
        }
    }

    /// Название для подписи на пробеле.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Ru => "Русский",
            Lang::En => "English",
        }
    }

    fn index(self) -> usize {
        self.code() as usize
    }

    pub fn next(self) -> Lang {
        Lang::ALL[(self.index() + 1) % Lang::ALL.len()]
    }

    pub fn prev(self) -> Lang {
        let n = Lang::ALL.len();
        Lang::ALL[(self.index() + n - 1) % n]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Char,
    Shift,
    Backspace,
    Space,
    Enter,
    ToSymbols,
    ToLetters,
    Spacer,
    /// Кнопка настроек в меню знаков: открывает дополнительное меню.
    Settings,
    /// «Назад» из дополнительного меню настроек.
    MenuBack,
    /// Квадратная кнопка в меню настроек: включает и выключает плавающий режим.
    FloatToggle,
    /// Квадратная кнопка в меню настроек: открывает экран настроек приложения.
    SettingsOpen,
    /// Квадратная кнопка в меню настроек: открывает палитру выбора цвета прямо на клавиатуре.
    ColorOpen,
    /// Кнопка на палитре: вернуть стандартный цвет.
    ColorReset,
    /// Квадратная кнопка в меню настроек: включает изменение высоты клавиатуры («хвостик» над ней).
    ResizeOpen,
    /// Квадратная кнопка в меню настроек: проверяет обновления приложения.
    UpdateOpen,
    /// Квадратная кнопка в меню настроек: открывает буфер обмена прямо на клавиатуре.
    ClipOpen,
    /// Кнопка в буфере обмена: убрать из него все записи.
    ClipClear,
    /// Карточка записи буфера обмена (номер: 0 — самая новая): касание вставляет запись,
    /// долгое нажатие убирает её из буфера.
    ClipItem(usize),
    /// Квадратная кнопка в меню настроек: открывает шаблоны сообщений прямо на клавиатуре.
    TemplateOpen,
    /// Кнопка в панели шаблонов: открыть редактор нового шаблона.
    TemplateAdd,
    /// Квадратная кнопка в меню настроек: открывает экран со списком слов, добавленных в словарь.
    WordsOpen,
    /// Квадратная кнопка в меню настроек: открывает экран нейросети.
    AiOpen,
    /// Дополнительный ряд: дописать текст перед курсором нейросетью.
    AiContinue,
    /// Дополнительный ряд: исправить ошибки нейросетью.
    AiFix,
    /// Дополнительный ряд: переписать текст в текущем стиле.
    AiRewrite,
    /// Дополнительный ряд: дописать задачу — добавить по существу к тексту всего поля.
    AiTask,
    /// Кнопка «🙂»: расставить смайлики в тексте поля.
    AiEmoji,
    /// Дополнительный ряд, крайняя справа (над «х»): переключить стиль нейросети по кругу.
    AiStyle,
    /// Ряд заглушек на раскладке знаков, вторая справа: переключить загруженную модель по кругу.
    ModelNext,
    /// Ряд заглушек на раскладке знаков, крайняя справа: выпадающее меню с кнопками меню настроек.
    MenuDrop,
    /// Дополнительный ряд: пока не занятая кнопка.
    Stub,
    /// «Aa»: открыть или закрыть ряд кнопок оформления.
    FormatOpen,
    /// Кнопка оформления: бит 1 — жирный, 2 — курсив, 4 — подчёркнутый, 8 — зачёркнутый.
    Format(u8),
    /// Карточка шаблона (номер по порядку, 0 — первый): касание вставляет текст шаблона,
    /// долгое нажатие открывает его редактор.
    TemplateItem(usize),
}

/// `weight` — ширина клавиши относительно остальных в ряду.
/// `alt` — символ долгого нажатия («ё» на «е», «ъ» на «ь»).
#[derive(Clone, Debug)]
pub struct Key {
    pub label: String,
    pub kind: KeyKind,
    pub weight: f32,
    pub alt: Option<char>,
}

impl Key {
    pub fn new(label: &str, kind: KeyKind, weight: f32) -> Key {
        Key {
            label: label.to_string(),
            kind,
            weight,
            alt: None,
        }
    }

    fn ch(c: char) -> Key {
        Key::new(&c.to_string(), KeyKind::Char, 1.0)
    }

    fn with_alt(mut self, alt: char) -> Key {
        self.alt = Some(alt);
        self
    }
}

fn chars(s: &str) -> Vec<Key> {
    s.chars().map(Key::ch).collect()
}

/// Буквы строки; для пар (основная, дополнительная) задаётся символ долгого нажатия.
fn chars_alt(s: &str, alts: &[(char, char)]) -> Vec<Key> {
    s.chars()
        .map(|c| match alts.iter().find(|(base, _)| *base == c) {
            Some((_, alt)) => Key::ch(c).with_alt(*alt),
            None => Key::ch(c),
        })
        .collect()
}

fn spacer(weight: f32) -> Key {
    Key::new("", KeyKind::Spacer, weight)
}

fn backspace(weight: f32) -> Key {
    Key::new("⌫", KeyKind::Backspace, weight)
}

fn bottom_row(toggle_label: &str, toggle_kind: KeyKind) -> Vec<Key> {
    vec![
        Key::new(toggle_label, toggle_kind, 1.5),
        Key::ch(','),
        Key::new(" ", KeyKind::Space, 5.0),
        Key::ch('.'),
        Key::new("⏎", KeyKind::Enter, 1.5),
    ]
}

/// Дополнительный ряд над клавиатурой: столько кнопок, сколько в верхнем ряду русской раскладки.
/// Слева — экран нейросети, продолжение, исправление и смайлики; следом буфер обмена и частые
/// фразы (шаблоны) и «Aa»; дальше переписать и дописать задачу. Крайняя справа кнопка (над «х»
/// верхнего ряда букв) переключает стиль нейросети по кругу; перед ней (над «з») — дубликат
/// кнопки «скачать обновление» из выпадающего меню.
/// Кнопки «≡» и переключения модели живут не здесь, а в ряду заглушек на раскладке знаков
/// (`symbols_extra_row`).
pub fn extra_row() -> Vec<Key> {
    vec![
        Key::new("AI", KeyKind::AiOpen, 1.0),
        Key::new("→", KeyKind::AiContinue, 1.0),
        Key::new("✓", KeyKind::AiFix, 1.0),
        // Значок «:)» рисует `icons` в пикселях (жёлтый эмодзи выбивался из ряда).
        Key::new("", KeyKind::AiEmoji, 1.0),
        // Значки этих двух кнопок рисует `icons` в пикселях (подписи нет).
        Key::new("", KeyKind::ClipOpen, 1.0),
        Key::new("", KeyKind::TemplateOpen, 1.0),
        Key::new("Aa", KeyKind::FormatOpen, 1.0),
        Key::new("↻", KeyKind::AiRewrite, 1.0),
        Key::new("✍", KeyKind::AiTask, 1.0),
        // Дубликат кнопки «скачать обновление» из выпадающего меню (над «з»); значок рисует `icons`.
        Key::new("", KeyKind::UpdateOpen, 1.0),
        Key::new("Стиль", KeyKind::AiStyle, 1.0),
    ]
}

/// Дополнительный ряд на раскладке цифр и знаков (вместо ряда ИИ-кнопок):
/// столько кнопок, сколько в верхнем ряду с цифрами. Крайняя справа — «≡» (выпадающее меню с
/// кнопками меню настроек), левее неё — переключение модели нейросети; остальные — заглушки.
pub fn symbols_extra_row() -> Vec<Key> {
    let count = symbols()[0].len();
    let mut row = vec![Key::new("", KeyKind::Stub, 1.0); count - 2];
    row.push(Key::new("Мод.", KeyKind::ModelNext, 1.0));
    row.push(Key::new("≡", KeyKind::MenuDrop, 1.0));
    row
}

/// Буквы выбранного языка. Четыре ряда; последний — служебный (символы, запятая, пробел, точка, Enter).
pub fn letters(lang: Lang) -> Vec<Vec<Key>> {
    match lang {
        Lang::En => letters_en(),
        Lang::Ru => letters_ru(),
    }
}

/// Английская QWERTY. Сумма весов в каждом ряду = 10.
fn letters_en() -> Vec<Vec<Key>> {
    let mut row2 = vec![spacer(0.5)];
    row2.extend(chars("asdfghjkl"));
    row2.push(spacer(0.5));

    let mut row3 = vec![Key::new("⇧", KeyKind::Shift, 1.5)];
    row3.extend(chars("zxcvbnm"));
    row3.push(backspace(1.5));

    vec![
        chars("qwertyuiop"),
        row2,
        row3,
        bottom_row("?123", KeyKind::ToSymbols),
    ]
}

/// Русская ЙЦУКЕН (11 + 11 + 9 букв). «ё» — долгое нажатие на «е», «ъ» — на «ь».
/// Суммы весов рядов: 11, 11, 11.6, 10 (ширина клавиши считается в пределах своего ряда).
fn letters_ru() -> Vec<Vec<Key>> {
    let row1 = chars_alt("йцукенгшщзх", &[('е', 'ё')]);
    let row2 = chars("фывапролджэ");

    let mut row3 = vec![Key::new("⇧", KeyKind::Shift, 1.3)];
    row3.extend(chars_alt("ячсмитьбю", &[('ь', 'ъ')]));
    row3.push(backspace(1.3));

    vec![row1, row2, row3, bottom_row("?123", KeyKind::ToSymbols)]
}

/// Цифры и символы (общие для всех языков). Сумма весов в каждом ряду = 10.
/// В третьем ряду слева — пустая кнопка-заглушка (шестерёнка отсюда убрана; настройки — в «≡»).
pub fn symbols() -> Vec<Vec<Key>> {
    let mut row3 = vec![Key::new("", KeyKind::Stub, 1.5)];
    row3.extend(chars("*\"':;!?"));
    row3.push(backspace(1.5));

    vec![
        chars("1234567890"),
        chars("@#$%&-+()/"),
        row3,
        bottom_row("ABC", KeyKind::ToLetters),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(row: &[Key]) -> f32 {
        row.iter().map(|k| k.weight).sum()
    }

    #[test]
    fn english_and_symbol_rows_sum_to_ten() {
        for row in letters(Lang::En).iter().chain(symbols().iter()) {
            assert!((sum(row) - 10.0).abs() < 1e-4, "ряд {:?}", row);
        }
    }

    #[test]
    fn russian_rows_have_expected_widths() {
        let ru = letters(Lang::Ru);
        for (row, want) in ru.iter().zip([11.0f32, 11.0, 11.6, 10.0]) {
            assert!((sum(row) - want).abs() < 1e-4, "ряд {:?}", row);
        }
    }

    #[test]
    fn symbols_have_empty_stub_in_place_of_gear_in_third_row() {
        let rows = symbols();
        let first = &rows[2][0];
        assert_eq!(first.kind, KeyKind::Stub);
        assert!(first.label.is_empty());
        assert!((first.weight - 1.5).abs() < 1e-4);
    }

    #[test]
    fn four_rows_each() {
        assert_eq!(letters(Lang::En).len(), 4);
        assert_eq!(letters(Lang::Ru).len(), 4);
        assert_eq!(symbols().len(), 4);
    }

    #[test]
    fn russian_letters_are_cyrillic_and_complete() {
        // 11 + 11 + 9 = 31 буква; «ё» и «ъ» — на долгом нажатии, всего 33 буквы алфавита.
        let ru = letters(Lang::Ru);
        let mut labels: Vec<char> = Vec::new();
        for row in ru.iter().take(3) {
            for key in row.iter().filter(|k| k.kind == KeyKind::Char) {
                labels.push(key.label.chars().next().unwrap());
                if let Some(alt) = key.alt {
                    labels.push(alt);
                }
            }
        }
        assert_eq!(labels.len(), 33);
        for c in labels {
            assert!(
                ('\u{0430}'..='\u{044F}').contains(&c) || c == '\u{0451}',
                "не кириллица: {:?}",
                c
            );
        }
    }

    #[test]
    fn russian_alts() {
        let ru = letters(Lang::Ru);
        let find = |label: &str| {
            ru.iter()
                .flatten()
                .find(|k| k.label == label)
                .and_then(|k| k.alt)
        };
        assert_eq!(find("е"), Some('ё'));
        assert_eq!(find("ь"), Some('ъ'));
        assert_eq!(find("а"), None);
    }

    #[test]
    fn lang_cycle_and_codes() {
        assert_eq!(Lang::Ru.next(), Lang::En);
        assert_eq!(Lang::En.next(), Lang::Ru);
        assert_eq!(Lang::Ru.prev(), Lang::En);
        for l in Lang::ALL {
            assert_eq!(Lang::from_code(l.code()), l);
        }
        assert_eq!(Lang::from_code(99), Lang::Ru);
    }

    #[test]
    fn extra_row_has_clip_and_templates_after_emoji_and_keeps_eleven_keys() {
        let row = extra_row();
        assert_eq!(row.len(), 11);
        let pos = |kind: KeyKind| row.iter().position(|k| k.kind == kind).unwrap();
        assert_eq!(pos(KeyKind::ClipOpen), pos(KeyKind::AiEmoji) + 1);
        assert_eq!(pos(KeyKind::TemplateOpen), pos(KeyKind::ClipOpen) + 1);
        assert!(pos(KeyKind::TemplateOpen) < pos(KeyKind::AiRewrite));
        // Ни одна из прежних кнопок ряда не потерялась (стиль переехал в выпадающее меню).
        for kind in [
            KeyKind::AiOpen,
            KeyKind::AiContinue,
            KeyKind::AiFix,
            KeyKind::AiRewrite,
            KeyKind::AiTask,
        ] {
            assert!(row.iter().any(|k| k.kind == kind), "нет {:?}", kind);
        }
    }

    #[test]
    fn extra_row_ends_with_the_style_button_above_the_last_letter() {
        let row = extra_row();
        let n = row.len();
        assert_eq!(row[n - 1].kind, KeyKind::AiStyle);
        assert!(row.iter().all(|k| k.kind != KeyKind::MenuDrop && k.kind != KeyKind::ModelNext));
        // Ширина ряда такая же, как у верхнего ряда русских букв: «Стиль» стоит над «х».
        let top = letters(Lang::Ru).remove(0);
        assert_eq!(n, top.len());
        assert!((sum(&row) - sum(&top)).abs() < 1e-4);
        assert_eq!(top[n - 1].label, "х");
    }

    #[test]
    fn symbols_extra_row_has_stubs_then_model_and_dropdown_buttons() {
        let row = symbols_extra_row();
        let n = row.len();
        assert_eq!(n, symbols()[0].len());
        assert_eq!(n, 10);
        assert_eq!(row[n - 1].kind, KeyKind::MenuDrop);
        assert_eq!(row[n - 2].kind, KeyKind::ModelNext);
        assert!(row[..n - 2].iter().all(|k| k.kind == KeyKind::Stub));
        assert!((sum(&row) - 10.0).abs() < 1e-4);
    }
}
