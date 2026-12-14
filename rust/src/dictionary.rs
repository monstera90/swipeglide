// Версия: 1.1 (14.12)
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

    /// Все слова с частотами (порядок не определён). Нужен декодеру свайпа.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u32)> + '_ {
        self.freq.iter().map(|(w, f)| (w.as_str(), *f))
    }
}

struct Store {
    ru: Option<Dictionary>,
    en: Option<Dictionary>,
}

static STORE: Mutex<Store> = Mutex::new(Store { ru: None, en: None });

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
    fn store_loads_and_summarizes() {
        let n = load(Lang::Ru, SAMPLE);
        assert_eq!(n, 3);
        let found = with(Lang::Ru, |d| d.map(|d| d.contains("привет")));
        assert_eq!(found, Some(true));
        assert!(summary().contains("русский — 3"));
    }
}
