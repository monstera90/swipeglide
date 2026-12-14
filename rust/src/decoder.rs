// Версия: 1.1 (14.12)
//! Декодер свайпа (glide-ввода): по траектории пальца находит слово из словаря.
//!
//! Подход вроде SHARK2: у каждого слова есть «идеальный путь» — ломаная через центры
//! клавиш его букв. Путь пальца и идеальный путь ресемплируются в одинаковое число точек
//! и сравниваются по положению (канал «место») и по форме (канал «форма», без учёта
//! сдвига и масштаба). Кандидатов заранее отсекают по первой и последней букве (палец
//! должен начинаться и заканчиваться рядом с ними) и по длине пути. Итоговая оценка
//! учитывает частоту слова из словаря; слова личного словаря пользователя (то, что он набрал по
//! буквам) получают дополнительный бонус.
//!
//! Модуль не зависит от Android и от глобального хранилища словарей: словарь приходит
//! параметром, поэтому всё проверяется тестами `cargo test` на маленьких словарях.
//! Геометрию клавиш (центры букв) отдаёт `Keyboard::glide_geometry`.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::dictionary::Dictionary;

/// В скольких точках сравниваются пути.
pub const RESAMPLE_POINTS: usize = 32;
/// Первая и последняя буквы слова должны лежать не дальше этого (в ширинах клавиши) от
/// начала и конца жеста: помещаются клавиши-соседи, в том числе по диагонали.
pub const END_RADIUS_KEYS: f32 = 1.8;
/// Допустимое отношение длины пути пальца к длине идеального пути слова.
pub const MIN_LENGTH_RATIO: f32 = 0.5;
pub const MAX_LENGTH_RATIO: f32 = 2.0;
/// Жест короче (в ширинах клавиши) — это не свайп, а случайный сдвиг при нажатии.
pub const MIN_GLIDE_KEYS: f32 = 0.8;
/// Вес канала формы относительно канала места.
const SHAPE_WEIGHT: f32 = 1.0;
/// Вес расстояния от начала и конца жеста до первой и последней букв: концы жеста
/// надёжнее середины, поэтому их промах стоит дороже.
const END_WEIGHT: f32 = 0.6;
/// Разброс «ошибки» (в ширинах клавиши) в оценке: чем меньше, тем строже форма.
const SIGMA: f32 = 0.4;
/// Вес логарифма частоты слова в оценке.
const FREQ_WEIGHT: f32 = 0.4;

type Point = (f32, f32);

/// Центры букв раскладки и размер клавиши (единица измерения расстояний).
pub struct Geometry {
    centers: HashMap<char, Point>,
    unit: f32,
}

impl Geometry {
    /// `keys` — (буква в нижнем регистре, x и y центра клавиши, px); у одной клавиши может
    /// быть несколько букв («е» и «ё»). `unit` — ширина клавиши, px.
    pub fn new(keys: &[(char, f32, f32)], unit: f32) -> Geometry {
        let mut centers = HashMap::new();
        for &(c, x, y) in keys {
            centers.insert(c, (x, y));
        }
        Geometry { centers, unit }
    }

    pub fn unit(&self) -> f32 {
        self.unit
    }

    pub fn center(&self, c: char) -> Option<(f32, f32)> {
        self.centers.get(&c).copied()
    }

    /// Идеальный путь слова: центры клавиш его букв. Подряд идущие буквы одной клавиши
    /// («лл», «е»/«ё») схлопываются в одну точку, апостроф пропускается. `None`, если в
    /// слове есть буква без клавиши или пути нет вовсе.
    pub fn key_path(&self, word: &str) -> Option<Vec<(f32, f32)>> {
        let mut path: Vec<Point> = Vec::new();
        for c in word.chars() {
            if is_apostrophe(c) {
                continue;
            }
            let p = self.center(c)?;
            if path.last() != Some(&p) {
                path.push(p);
            }
        }
        if path.is_empty() {
            None
        } else {
            Some(path)
        }
    }
}

/// Кандидат: слово и оценка (меньше — лучше).
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub word: String,
    pub score: f32,
}

fn is_apostrophe(c: char) -> bool {
    c == '\'' || c == '\u{2019}'
}

fn dist(a: Point, b: Point) -> f32 {
    ((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)).sqrt()
}

fn path_len(p: &[Point]) -> f32 {
    p.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Ломаная в `n` точек, равноотстоящих по длине пути (первая и последняя — концы).
fn resample(p: &[Point], n: usize) -> Vec<Point> {
    if p.is_empty() || n == 0 {
        return Vec::new();
    }
    let total = path_len(p);
    if n < 2 || p.len() < 2 || total < 1e-6 {
        return vec![p[0]; n];
    }
    let step = total / (n - 1) as f32;
    let mut out: Vec<Point> = Vec::with_capacity(n);
    out.push(p[0]);
    let mut cur = p[0];
    let mut need = step;
    let mut j = 1;
    while out.len() < n - 1 && j < p.len() {
        let b = p[j];
        let seg = dist(cur, b);
        if seg >= need && seg > 0.0 {
            let t = need / seg;
            cur = (cur.0 + (b.0 - cur.0) * t, cur.1 + (b.1 - cur.1) * t);
            out.push(cur);
            need = step;
        } else {
            need -= seg;
            cur = b;
            j += 1;
        }
    }
    let last = p[p.len() - 1];
    while out.len() < n {
        out.push(last);
    }
    out
}

/// Форма без сдвига и масштаба: центр тяжести в нуле, среднеквадратичный радиус — 1.
fn normalize(p: &[Point]) -> Vec<Point> {
    let n = p.len() as f32;
    if p.is_empty() {
        return Vec::new();
    }
    let cx = p.iter().map(|q| q.0).sum::<f32>() / n;
    let cy = p.iter().map(|q| q.1).sum::<f32>() / n;
    let var = p
        .iter()
        .map(|q| (q.0 - cx) * (q.0 - cx) + (q.1 - cy) * (q.1 - cy))
        .sum::<f32>()
        / n;
    let s = if var.sqrt() < 1e-6 { 1.0 } else { var.sqrt() };
    p.iter().map(|q| ((q.0 - cx) / s, (q.1 - cy) / s)).collect()
}

fn mean_dist(a: &[Point], b: &[Point]) -> f32 {
    let n = a.len().min(b.len());
    if n == 0 {
        return f32::MAX;
    }
    let sum: f32 = a.iter().zip(b.iter()).map(|(p, q)| dist(*p, *q)).sum();
    sum / n as f32
}

/// Убирает подряд идущие одинаковые точки.
fn dedup(points: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for &p in points {
        if out.last() != Some(&p) {
            out.push(p);
        }
    }
    out
}

/// Бонус личному слову (из словаря пользователя). Он сдвигает выбор между похожими путями,
/// но не заставляет выбирать слово, чей путь явно не подходит: по силе это как если бы слово
/// стало заметно чаще. Чем чаще слово набирали, тем больше бонус (до `USER_COUNT_CAP` раз).
pub const USER_BOOST: f32 = 1.0;
pub const USER_COUNT_WEIGHT: f32 = 0.3;
pub const USER_COUNT_CAP: f32 = 30.0;
/// Частота личного слова, которого нет в основном словаре (или она меньше): как у среднего слова.
pub const USER_MIN_FREQ: u32 = 1000;

/// То, что не зависит от слова: подготовленная траектория пальца.
struct Query {
    start: Point,
    end: Point,
    user_len: f32,
    user_place: Vec<Point>,
    user_shape: Vec<Point>,
    max_end: f32,
}

/// Оценка слова (меньше — лучше) или `None`, если слово не подходит.
/// `freq` — частота из основного словаря (0, если слова там нет),
/// `user_count` — сколько раз пользователь набрал слово (`None` — не личное).
fn score_word(geo: &Geometry, q: &Query, word: &str, freq: u32, user_count: Option<u32>) -> Option<f32> {
    let unit = geo.unit();
    // Дешёвый отсев по первой и последней букве, пока пути не построены.
    let first = word.chars().find(|c| !is_apostrophe(*c))?;
    let c0 = geo.center(first)?;
    let d0 = dist(c0, q.start);
    if d0 > q.max_end {
        return None;
    }
    let last = word.chars().rev().find(|c| !is_apostrophe(*c))?;
    let c1 = geo.center(last)?;
    let d1 = dist(c1, q.end);
    if d1 > q.max_end {
        return None;
    }
    let ideal = geo.key_path(word)?;
    // Слово из одной клавиши («аа») свайпом не вводится.
    if ideal.len() < 2 {
        return None;
    }
    let ideal_len = path_len(&ideal);
    if ideal_len <= 0.0 {
        return None;
    }
    let ratio = q.user_len / ideal_len;
    if !(MIN_LENGTH_RATIO..=MAX_LENGTH_RATIO).contains(&ratio) {
        return None;
    }
    let ideal_place = resample(&ideal, RESAMPLE_POINTS);
    let place = mean_dist(&ideal_place, &q.user_place) / unit;
    let shape = mean_dist(&normalize(&ideal_place), &q.user_shape);
    let cost = place + SHAPE_WEIGHT * shape + END_WEIGHT * (d0 + d1) / unit;
    let (eff_freq, user_bonus) = match user_count {
        Some(c) => (
            freq.max(USER_MIN_FREQ),
            USER_BOOST + USER_COUNT_WEIGHT * (c as f32).min(USER_COUNT_CAP).ln(),
        ),
        None => (freq, 0.0),
    };
    Some(cost * cost / (2.0 * SIGMA * SIGMA) - FREQ_WEIGHT * (1.0 + eff_freq as f32).ln() - user_bonus)
}

/// До `max` лучших слов для траектории `points` (px), лучшее — первым.
/// Пустой результат: жест слишком короткий, словарь пуст или никто не подошёл.
pub fn decode(geo: &Geometry, dict: &Dictionary, points: &[(f32, f32)], max: usize) -> Vec<Candidate> {
    decode_with_user(geo, dict, None, points, max)
}

/// То же, что [`decode`], но с личным словарём пользователя: его слова получают бонус,
/// а слова, которых нет в основном словаре, тоже участвуют в выборе.
pub fn decode_with_user<'a>(
    geo: &Geometry,
    dict: &'a Dictionary,
    user: Option<&'a Dictionary>,
    points: &[(f32, f32)],
    max: usize,
) -> Vec<Candidate> {
    let unit = geo.unit();
    if unit <= 0.0 || max == 0 {
        return Vec::new();
    }
    let user_pts = dedup(points);
    if user_pts.len() < 2 {
        return Vec::new();
    }
    let user_len = path_len(&user_pts);
    if user_len < MIN_GLIDE_KEYS * unit {
        return Vec::new();
    }
    let user_place = resample(&user_pts, RESAMPLE_POINTS);
    let q = Query {
        start: user_pts[0],
        end: user_pts[user_pts.len() - 1],
        user_len,
        user_shape: normalize(&user_place),
        user_place,
        max_end: END_RADIUS_KEYS * unit,
    };

    let mut found: Vec<(f32, &str)> = Vec::new();
    for (word, freq) in dict.iter() {
        let user_count = user.and_then(|u| u.freq(word));
        if let Some(score) = score_word(geo, &q, word, freq, user_count) {
            found.push((score, word));
        }
    }
    if let Some(u) = user {
        // Личные слова, которых нет в основном словаре.
        for (word, count) in u.iter() {
            if dict.contains(word) {
                continue;
            }
            if let Some(score) = score_word(geo, &q, word, 0, Some(count)) {
                found.push((score, word));
            }
        }
    }
    found.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.1.cmp(b.1))
    });
    found.truncate(max);
    found
        .into_iter()
        .map(|(score, word)| Candidate {
            word: word.to_string(),
            score,
        })
        .collect()
}

/// Лучшее слово для траектории или `None`.
pub fn best(geo: &Geometry, dict: &Dictionary, points: &[(f32, f32)]) -> Option<String> {
    best_with_user(geo, dict, None, points)
}

/// Лучшее слово с учётом личного словаря или `None`.
pub fn best_with_user<'a>(
    geo: &Geometry,
    dict: &'a Dictionary,
    user: Option<&'a Dictionary>,
    points: &[(f32, f32)],
) -> Option<String> {
    decode_with_user(geo, dict, user, points, 1)
        .into_iter()
        .next()
        .map(|c| c.word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyboard::Keyboard;
    use crate::layout::Lang;
    use std::collections::HashSet;
    use std::time::Instant;

    /// Клавиатура 360×(высота) px, как на телефоне: геометрия для декодера.
    fn geometry(lang: Lang) -> Geometry {
        let mut k = Keyboard::new(1.0, 1.0);
        k.set_lang(lang);
        k.reset(0);
        let h = k.height_px() as f32;
        k.resize(360.0, h);
        k.glide_geometry().expect("геометрия")
    }

    fn dict_of(words: &[(&str, u32)]) -> Dictionary {
        let text: String = words.iter().map(|(w, f)| format!("{}\t{}\n", w, f)).collect();
        Dictionary::parse(&text)
    }

    /// Детерминированный генератор (xorshift64*): тесты без внешних крейтов и без случайности.
    struct Rng(u64);

    impl Rng {
        fn next_u64(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        /// Равномерно на [0, 1).
        fn unit(&mut self) -> f32 {
            (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
        }
        /// Примерно нормальное, среднее 0, разброс 1 (сумма 12 равномерных минус 6).
        fn gauss(&mut self) -> f32 {
            let mut s = 0.0;
            for _ in 0..12 {
                s += self.unit();
            }
            s - 6.0
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next_u64() % n as u64) as usize
        }
    }

    /// Свайп по слову: ломаная через центры клавиш, у вершин смещение `noise` и общий
    /// сдвиг `bias` (в ширинах клавиши), точки через каждые ~6 px.
    fn swipe(geo: &Geometry, word: &str, noise: f32, bias: f32, rng: &mut Rng) -> Vec<(f32, f32)> {
        let unit = geo.unit();
        let ideal = geo.key_path(word).expect("путь слова");
        let bx = rng.gauss() * bias * unit;
        let by = rng.gauss() * bias * unit * 0.8;
        let verts: Vec<Point> = ideal
            .iter()
            .map(|p| {
                (
                    p.0 + bx + rng.gauss() * noise * unit,
                    p.1 + by + rng.gauss() * noise * unit * 0.7,
                )
            })
            .collect();
        let mut out = vec![verts[0]];
        for w in verts.windows(2) {
            let seg = dist(w[0], w[1]);
            let n = ((seg / 6.0) as usize).max(1);
            for i in 1..=n {
                let t = i as f32 / n as f32;
                out.push((w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t));
            }
        }
        out
    }

    fn exact(geo: &Geometry, word: &str) -> Vec<(f32, f32)> {
        swipe(geo, word, 0.0, 0.0, &mut Rng(1))
    }

    // ------------------------------------------------------------ идеальный путь

    #[test]
    fn key_path_collapses_double_letters() {
        let geo = geometry(Lang::En);
        assert_eq!(geo.key_path("book").unwrap().len(), 3);
        assert_eq!(geo.key_path("see").unwrap().len(), 2);
        assert_eq!(geo.key_path("hello").unwrap().len(), 4);
    }

    #[test]
    fn key_path_skips_apostrophe() {
        let geo = geometry(Lang::En);
        assert_eq!(geo.key_path("don't"), geo.key_path("dont"));
        assert_eq!(geo.key_path("it\u{2019}s"), geo.key_path("its"));
    }

    #[test]
    fn key_path_rejects_letters_without_key() {
        let geo = geometry(Lang::En);
        assert!(geo.key_path("caf\u{e9}").is_none());
        assert!(geo.key_path("").is_none());
        assert!(geo.key_path("'").is_none());
    }

    #[test]
    fn yo_and_ye_share_one_key() {
        let geo = geometry(Lang::Ru);
        assert_eq!(geo.key_path("ёж"), geo.key_path("еж"));
        assert_eq!(geo.center('ъ'), geo.center('ь'));
    }

    #[test]
    fn same_key_letters_collapse() {
        let geo = geometry(Lang::Ru);
        // «ь» и «ъ» — одна клавиша.
        assert_eq!(geo.key_path("аьъ").unwrap().len(), 2);
    }

    // ------------------------------------------------------------ ресемплирование

    #[test]
    fn resample_keeps_ends_and_spacing() {
        let p = vec![(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)];
        let r = resample(&p, 5);
        assert_eq!(r.len(), 5);
        assert_eq!(r[0], (0.0, 0.0));
        assert_eq!(r[4], (100.0, 100.0));
        // Длина 200, шаг 50: вторая точка (50, 0), третья — угол (100, 0).
        assert!((r[1].0 - 50.0).abs() < 1e-3 && r[1].1.abs() < 1e-3);
        assert!((r[2].0 - 100.0).abs() < 1e-3 && r[2].1.abs() < 1e-3);
    }

    #[test]
    fn resample_degenerate_inputs() {
        assert!(resample(&[], 4).is_empty());
        assert_eq!(resample(&[(3.0, 4.0)], 3), vec![(3.0, 4.0); 3]);
        assert_eq!(resample(&[(3.0, 4.0), (3.0, 4.0)], 3), vec![(3.0, 4.0); 3]);
    }

    // ------------------------------------------------------------ декодирование

    // ------------------------------------------------------------ личный словарь

    #[test]
    fn user_word_wins_between_identical_paths() {
        // «hell» и «hel» рисуют один и тот же путь: без личного словаря решает частота.
        let geo = geometry(Lang::En);
        let dict = dict_of(&[("hell", 1000), ("hel", 900)]);
        let path = exact(&geo, "hel");
        assert_eq!(best(&geo, &dict, &path).as_deref(), Some("hell"));
        let user = dict_of(&[("hel", 5)]);
        assert_eq!(
            best_with_user(&geo, &dict, Some(&user), &path).as_deref(),
            Some("hel")
        );
    }

    #[test]
    fn user_word_missing_from_main_dictionary_is_found() {
        let geo = geometry(Lang::Ru);
        let dict = dict_of(&[("привет", 3000), ("мир", 2000)]);
        let path = exact(&geo, "клавиатура");
        assert_ne!(best(&geo, &dict, &path).as_deref(), Some("клавиатура"));
        let user = dict_of(&[("клавиатура", 1)]);
        assert_eq!(
            best_with_user(&geo, &dict, Some(&user), &path).as_deref(),
            Some("клавиатура")
        );
    }

    #[test]
    fn user_word_does_not_beat_a_clearly_different_path() {
        let geo = geometry(Lang::En);
        let dict = dict_of(&[("hello", 1000)]);
        let user = dict_of(&[("world", 30)]);
        let path = exact(&geo, "hello");
        assert_eq!(
            best_with_user(&geo, &dict, Some(&user), &path).as_deref(),
            Some("hello")
        );
    }

    #[test]
    fn more_typed_word_gets_bigger_bonus() {
        let geo = geometry(Lang::En);
        let dict = dict_of(&[("hell", 1000), ("hel", 1000)]);
        let path = exact(&geo, "hel");
        let once = dict_of(&[("hel", 1)]);
        let often = dict_of(&[("hel", 20)]);
        let a = decode_with_user(&geo, &dict, Some(&once), &path, 2);
        let b = decode_with_user(&geo, &dict, Some(&often), &path, 2);
        let score = |list: &[Candidate], w: &str| list.iter().find(|c| c.word == w).map(|c| c.score).unwrap();
        assert!(score(&b, "hel") < score(&a, "hel"));
    }

    #[test]
    fn exact_paths_decode_to_their_words_ru() {
        let geo = geometry(Lang::Ru);
        let words = [
            ("еж", 500),
            ("она", 5000),
            ("лето", 800),
            ("привет", 3000),
            ("мир", 2000),
            ("дом", 2500),
            ("сумма", 300),
            ("ванна", 200),
            ("что", 9000),
            ("как", 8000),
        ];
        let dict = dict_of(&words);
        for (w, _) in words {
            assert_eq!(best(&geo, &dict, &exact(&geo, w)).as_deref(), Some(w), "слово {}", w);
        }
    }

    #[test]
    fn exact_paths_decode_to_their_words_en() {
        let geo = geometry(Lang::En);
        let words = [
            ("the", 9000),
            ("hello", 800),
            ("book", 700),
            ("see", 1500),
            ("all", 2500),
            ("is", 7000),
            ("it", 7500),
            ("to", 8000),
            ("don't", 900),
            ("world", 1200),
        ];
        let dict = dict_of(&words);
        for (w, _) in words {
            assert_eq!(best(&geo, &dict, &exact(&geo, w)).as_deref(), Some(w), "слово {}", w);
        }
    }

    #[test]
    fn double_letters_and_short_words_in_a_crowd() {
        // Рядом лежат слова с теми же началом и концом: различать должна форма.
        let geo = geometry(Lang::Ru);
        let dict = dict_of(&[
            ("она", 1000),
            ("оно", 1000),
            ("они", 1000),
            ("она", 1000),
            ("ванна", 1000),
            ("вина", 1000),
            ("лето", 1000),
            ("лепо", 1000),
            ("еж", 1000),
            ("ей", 1000),
            ("ем", 1000),
        ]);
        for w in ["она", "оно", "они", "ванна", "вина", "лето", "еж", "ей", "ем"] {
            assert_eq!(best(&geo, &dict, &exact(&geo, w)).as_deref(), Some(w), "слово {}", w);
        }
    }

    #[test]
    fn frequency_breaks_ties_between_identical_paths() {
        // «ёж» в словаре хранится как «еж»; два слова с одним путём — выигрывает частое.
        let geo = geometry(Lang::En);
        let dict = dict_of(&[("thee", 10), ("the", 5000)]);
        assert_eq!(best(&geo, &dict, &exact(&geo, "the")).as_deref(), Some("the"));
        let dict = dict_of(&[("thee", 5000), ("the", 10)]);
        assert_eq!(best(&geo, &dict, &exact(&geo, "the")).as_deref(), Some("thee"));
    }

    #[test]
    fn decode_returns_sorted_candidates() {
        let geo = geometry(Lang::En);
        let dict = dict_of(&[("hello", 1000), ("jello", 1000), ("hallo", 1000), ("hullo", 1000)]);
        let list = decode(&geo, &dict, &exact(&geo, "hello"), 3);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].word, "hello");
        assert!(list.windows(2).all(|w| w[0].score <= w[1].score));
    }

    #[test]
    fn noisy_swipes_mostly_decode_correctly() {
        let geo = geometry(Lang::En);
        let words = [
            ("the", 9000),
            ("hello", 1200),
            ("world", 1500),
            ("people", 1000),
            ("because", 1100),
            ("morning", 900),
            ("water", 1300),
            ("friend", 1000),
            ("table", 800),
            ("number", 950),
            ("question", 700),
            ("thing", 1600),
            ("house", 1400),
            ("light", 1250),
            ("music", 1050),
            ("again", 1700),
            ("never", 1800),
            ("where", 2100),
            ("would", 2200),
            ("school", 750),
        ];
        let dict = dict_of(&words);
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let (mut total, mut ok) = (0, 0);
        for _ in 0..10 {
            for (w, _) in words {
                total += 1;
                let path = swipe(&geo, w, 0.12, 0.08, &mut rng);
                if best(&geo, &dict, &path).as_deref() == Some(w) {
                    ok += 1;
                }
            }
        }
        assert!(ok * 100 >= total * 85, "верно {} из {}", ok, total);
    }

    #[test]
    fn noisy_russian_swipes_mostly_decode_correctly() {
        let geo = geometry(Lang::Ru);
        let words = [
            ("привет", 3000),
            ("пока", 2000),
            ("спасибо", 2500),
            ("хорошо", 2200),
            ("сегодня", 1800),
            ("человек", 1500),
            ("работа", 1400),
            ("вопрос", 1100),
            ("большой", 1000),
            ("время", 2600),
            ("только", 2400),
            ("может", 2300),
            ("ночь", 900),
            ("дорога", 800),
            ("письмо", 700),
            ("телефон", 1200),
            ("музыка", 850),
            ("весна", 600),
            ("река", 950),
            ("город", 1300),
        ];
        let dict = dict_of(&words);
        let mut rng = Rng(0xD1B5_4A32_D192_ED03);
        let (mut total, mut ok) = (0, 0);
        for _ in 0..10 {
            for (w, _) in words {
                total += 1;
                let path = swipe(&geo, w, 0.12, 0.08, &mut rng);
                if best(&geo, &dict, &path).as_deref() == Some(w) {
                    ok += 1;
                }
            }
        }
        assert!(ok * 100 >= total * 85, "верно {} из {}", ok, total);
    }

    #[test]
    fn nothing_for_short_or_empty_gesture() {
        let geo = geometry(Lang::En);
        let dict = dict_of(&[("hello", 1000), ("it", 1000)]);
        assert!(decode(&geo, &dict, &[], 3).is_empty());
        assert!(decode(&geo, &dict, &[(100.0, 30.0)], 3).is_empty());
        // Сдвиг на пару пикселей — не свайп.
        assert!(decode(&geo, &dict, &[(100.0, 30.0), (103.0, 31.0)], 3).is_empty());
        let (x, y) = geo.center('h').unwrap();
        assert!(best(&geo, &dict, &[(x, y), (x + 2.0, y)]).is_none());
    }

    #[test]
    fn nothing_for_empty_dictionary_or_no_match() {
        let geo = geometry(Lang::En);
        let empty = Dictionary::parse("");
        assert!(best(&geo, &empty, &exact(&geo, "hello")).is_none());
        // В словаре нет ничего, что начиналось бы рядом с «h» и кончалось рядом с «o».
        let dict = dict_of(&[("quiz", 1000), ("zap", 1000)]);
        assert!(best(&geo, &dict, &exact(&geo, "hello")).is_none());
    }

    #[test]
    fn words_with_unknown_letters_are_ignored() {
        let geo = geometry(Lang::En);
        let dict = dict_of(&[("caf\u{e9}", 5000), ("cafe", 10)]);
        assert_eq!(best(&geo, &dict, &exact(&geo, "cafe")).as_deref(), Some("cafe"));
    }

    #[test]
    fn single_key_words_are_not_decoded() {
        let geo = geometry(Lang::En);
        let dict = dict_of(&[("aaa", 5000)]);
        let (x, y) = geo.center('a').unwrap();
        let wiggle = [(x, y), (x + 30.0, y), (x, y)];
        assert!(best(&geo, &dict, &wiggle).is_none());
    }

    // ------------------------------------------------------------ быстродействие

    /// Словарь из 50 тысяч разных «слов» (случайные буквы алфавита) плюс настоящие слова.
    fn big_dict(lang: Lang, real: &[&str]) -> Dictionary {
        let alphabet: Vec<char> = match lang {
            Lang::Ru => ('а'..='я').collect(),
            Lang::En => ('a'..='z').collect(),
        };
        let mut rng = Rng(0x1234_5678_9ABC_DEF1);
        let mut seen: HashSet<String> = HashSet::new();
        let mut text = String::new();
        for w in real {
            seen.insert(w.to_string());
            text.push_str(&format!("{}\t{}\n", w, 100_000));
        }
        while seen.len() < 50_000 {
            let len = 2 + rng.below(8);
            let w: String = (0..len).map(|_| alphabet[rng.below(alphabet.len())]).collect();
            if seen.insert(w.clone()) {
                text.push_str(&format!("{}\t{}\n", w, 1 + rng.below(1000)));
            }
        }
        Dictionary::parse(&text)
    }

    #[test]
    fn fifty_thousand_words_decode_fast_enough() {
        for (lang, real) in [(Lang::En, ["hello", "world"]), (Lang::Ru, ["привет", "работа"])] {
            let geo = geometry(lang);
            let dict = big_dict(lang, &real);
            assert_eq!(dict.len(), 50_000);
            for w in real {
                let path = exact(&geo, w);
                let t = Instant::now();
                let got = best(&geo, &dict, &path);
                let ms = t.elapsed().as_millis();
                assert_eq!(got.as_deref(), Some(w));
                // `cargo test` собирает без оптимизаций, поэтому запас большой.
                assert!(ms < 3000, "декодирование заняло {} мс", ms);
            }
        }
    }
}
