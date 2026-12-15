// Версия: 1.3 (15.12)
//! Словари: разбор файлов `dict/<язык>.txt` и общее хранилище в процессе.
//!
//! Формат файла (его пишет `tools/build_dict.py`): «слово<TAB>частота» на строку, строки,
//! начинающиеся с «#», — комментарии. Слова в нижнем регистре, «ё» заменена на «е».
//! Kotlin читает файл из assets и передаёт текст сюда через `Native.dictLoad`.
//! Не зависит от Android, покрыт тестами (`cargo test` в папке `rust/`).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use crate::layout::Lang;

/// Слова одного языка с частотами.
#[derive(Default)]
pub struct Dictionary {
    freq: HashMap<String, u32>,
}

impl Dictionary {
    /// Разбор текста файла. Битые строки пропускаются.
    pub fn parse(text: &str) -> Dictionary {
        let mut freq: HashMap<String, u32> = HashMap::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('\t');
            let (Some(word), Some(count)) = (parts.next(), parts.next()) else {
                continue;
            };
            let Ok(count) = count.trim().parse::<u32>() else {
                continue;
            };
            if word.is_empty() {
                continue;
            }
            freq.insert(word.to_string(), count);
        }
        Dictionary { freq }
    }

    pub fn len(&self) -> usize {
        self.freq.len()
    }

    pub fn is_empty(&self) -> bool {
        self.freq.is_empty()
    }

    /// Частота слова (в нижнем регистре, «ё» → «е») или `None`, если слова нет.
    pub fn freq(&self, word: &str) -> Option<u32> {
        self.freq.get(word).copied()
    }

    pub fn contains(&self, word: &str) -> bool {
        self.freq.contains_key(word)
    }

    /// Личный словарь: слово набрано ещё раз (счётчик +1). Новое слово при заполнении
    /// (`cap` слов) вытесняет самое редкое из старых.
    pub fn bump(&mut self, word: &str, cap: usize) {
        if let Some(c) = self.freq.get_mut(word) {
            *c = c.saturating_add(1);
            return;
        }
        if cap > 0 && self.freq.len() >= cap {
            let victim = self
                .freq
                .iter()
                .min_by(|a, b| a.1.cmp(b.1).then_with(|| a.0.cmp(b.0)))
                .map(|(w, _)| w.clone());
            if let Some(v) = victim {
                self.freq.remove(&v);
            }
        }
        self.freq.insert(word.to_string(), 1);
    }

    /// Убрать слово. `true`, если оно было.
    pub fn remove(&mut self, word: &str) -> bool {
        self.freq.remove(word).is_some()
    }

    /// Текст в том же формате, что и файл словаря: «слово<TAB>число», по убыванию числа.
    pub fn to_text(&self) -> String {
        let mut all: Vec<(&String, &u32)> = self.freq.iter().collect();
        all.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        let mut s = String::new();
        for (w, c) in all {
            s.push_str(w);
            s.push('\t');
            s.push_str(&c.to_string());
            s.push('\n');
        }
        s
    }

    /// Все слова с частотами (порядок не определён). Нужен декодеру свайпа.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u32)> + '_ {
        self.freq.iter().map(|(w, f)| (w.as_str(), *f))
    }
}

struct Store {
    ru: Option<Dictionary>,
    en: Option<Dictionary>,
    /// Личные слова пользователя (набранные по буквам): счётчик — сколько раз набрано.
    user_ru: Option<Dictionary>,
    user_en: Option<Dictionary>,
}

/// Сколько личных слов хранить на язык.
pub const MAX_USER_WORDS: usize = 5000;

static STORE: Mutex<Store> = Mutex::new(Store {
    ru: None,
    en: None,
    user_ru: None,
    user_en: None,
});

fn lock() -> MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Загрузить (или заменить) словарь языка из текста файла. Возвращает число слов.
pub fn load(lang: Lang, text: &str) -> usize {
    let dict = Dictionary::parse(text);
    let n = dict.len();
    let mut g = lock();
    match lang {
        Lang::Ru => g.ru = Some(dict),
        Lang::En => g.en = Some(dict),
    }
    n
}

/// Выполнить `f` над словарём языка (`None`, если он не загружен).
pub fn with<R>(lang: Lang, f: impl FnOnce(Option<&Dictionary>) -> R) -> R {
    let g = lock();
    let dict = match lang {
        Lang::Ru => g.ru.as_ref(),
        Lang::En => g.en.as_ref(),
    };
    f(dict)
}

/// Выполнить `f` над основным и личным словарями языка (каждый может отсутствовать).
pub fn with_all<R>(
    lang: Lang,
    f: impl FnOnce(Option<&Dictionary>, Option<&Dictionary>) -> R,
) -> R {
    let g = lock();
    let (main, user) = match lang {
        Lang::Ru => (g.ru.as_ref(), g.user_ru.as_ref()),
        Lang::En => (g.en.as_ref(), g.user_en.as_ref()),
    };
    f(main, user)
}

/// Загрузить личный словарь языка из текста файла. Возвращает число слов.
pub fn user_load(lang: Lang, text: &str) -> usize {
    let dict = Dictionary::parse(text);
    let n = dict.len();
    let mut g = lock();
    match lang {
        Lang::Ru => g.user_ru = Some(dict),
        Lang::En => g.user_en = Some(dict),
    }
    n
}

/// Текст личного словаря языка для сохранения в файл (пусто, если слов нет).
pub fn user_text(lang: Lang) -> String {
    let g = lock();
    let dict = match lang {
        Lang::Ru => g.user_ru.as_ref(),
        Lang::En => g.user_en.as_ref(),
    };
    dict.map(|d| d.to_text()).unwrap_or_default()
}

/// Запомнить слово (набрано ещё раз). `true`, если личный словарь изменился.
pub fn user_learn(lang: Lang, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let mut g = lock();
    let slot = match lang {
        Lang::Ru => &mut g.user_ru,
        Lang::En => &mut g.user_en,
    };
    slot.get_or_insert_with(Dictionary::default)
        .bump(word, MAX_USER_WORDS);
    true
}

/// Забыть одно личное слово языка. `true`, если оно было в личном словаре.
pub fn user_remove(lang: Lang, word: &str) -> bool {
    let mut g = lock();
    let slot = match lang {
        Lang::Ru => &mut g.user_ru,
        Lang::En => &mut g.user_en,
    };
    let Some(dict) = slot.as_mut() else {
        return false;
    };
    let removed = dict.remove(word);
    if dict.is_empty() {
        *slot = None;
    }
    removed
}

/// Забыть все личные слова всех языков.
pub fn user_clear() {
    let mut g = lock();
    g.user_ru = None;
    g.user_en = None;
}

fn describe(name: &str, dict: &Option<Dictionary>) -> String {
    match dict {
        Some(d) => format!("{} — {}", name, d.len()),
        None => format!("{} — не загружен", name),
    }
}

/// Строка для экрана-помощника: сколько слов в каждом словаре.
pub fn summary() -> String {
    let g = lock();
    format!(
        "Словари: {}; {}.",
        describe("русский", &g.ru),
        describe("English", &g.en)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# комментарий\n\
привет\t1000\n\
мир\t500\n\
\n\
битая строка без табуляции\n\
слово\tне_число\n\
дом\t42\n";

    #[test]
    fn parses_words_and_skips_garbage() {
        let d = Dictionary::parse(SAMPLE);
        assert_eq!(d.len(), 3);
        assert_eq!(d.freq("привет"), Some(1000));
        assert_eq!(d.freq("дом"), Some(42));
        assert!(d.contains("мир"));
        assert!(!d.contains("слово"));
        assert_eq!(d.freq("нет такого"), None);
    }

    #[test]
    fn iter_lists_all_words_with_frequencies() {
        let d = Dictionary::parse(SAMPLE);
        let mut all: Vec<(&str, u32)> = d.iter().collect();
        all.sort();
        assert_eq!(all, vec![("дом", 42), ("мир", 500), ("привет", 1000)]);
    }

    #[test]
    fn handles_crlf_and_empty_input() {
        let d = Dictionary::parse("а\t10\r\nб\t5\r\n");
        assert_eq!(d.freq("а"), Some(10));
        assert_eq!(d.freq("б"), Some(5));
        assert!(Dictionary::parse("").is_empty());
    }

    #[test]
    fn bump_counts_and_roundtrips_through_text() {
        let mut d = Dictionary::default();
        d.bump("мир", 10);
        d.bump("дом", 10);
        d.bump("мир", 10);
        assert_eq!(d.freq("мир"), Some(2));
        assert_eq!(d.to_text(), "мир\t2\nдом\t1\n");
        let back = Dictionary::parse(&d.to_text());
        assert_eq!(back.freq("мир"), Some(2));
        assert_eq!(back.freq("дом"), Some(1));
    }

    #[test]
    fn bump_evicts_rarest_word_when_full() {
        let mut d = Dictionary::default();
        d.bump("аа", 2);
        d.bump("аа", 2);
        d.bump("бб", 2);
        d.bump("вв", 2);
        assert_eq!(d.len(), 2);
        assert!(d.contains("аа"), "частое слово остаётся");
        assert!(d.contains("вв"), "новое слово принято");
        assert!(!d.contains("бб"), "самое редкое вытеснено");
    }

    #[test]
    fn user_store_learns_and_exports() {
        // Слово без свайпового пути («qqq» — одна клавиша), чтобы не влиять на другие тесты.
        assert!(user_learn(Lang::En, "qqq"));
        assert!(user_learn(Lang::En, "qqq"));
        let text = user_text(Lang::En);
        assert!(text.contains("qqq\t2"), "{}", text);
        assert!(!user_learn(Lang::En, ""));
    }

    #[test]
    fn user_store_removes_one_word() {
        // Слова без свайпового пути, чтобы не влиять на другие тесты.
        assert!(user_learn(Lang::Ru, "ъъъ"));
        assert!(user_learn(Lang::Ru, "ыыы"));
        assert!(user_remove(Lang::Ru, "ъъъ"));
        let text = user_text(Lang::Ru);
        assert!(!text.contains("ъъъ") && text.contains("ыыы\t1"), "{}", text);
        assert!(!user_remove(Lang::Ru, "ъъъ"), "второй раз слова уже нет");
        assert!(!user_remove(Lang::Ru, ""));
    }

    #[test]
    fn store_loads_and_summarizes() {
        let n = load(Lang::Ru, SAMPLE);
        assert_eq!(n, 3);
        let found = with(Lang::Ru, |d| d.map(|d| d.contains("привет")));
        assert_eq!(found, Some(true));
        assert!(summary().contains("русский — 3"));
    }
}
