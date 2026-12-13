//! Раскладки клавиатуры.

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
}

/// `weight` — ширина клавиши относительно остальных в ряду.
#[derive(Clone, Debug)]
pub struct Key {
    pub label: String,
    pub kind: KeyKind,
    pub weight: f32,
}

impl Key {
    pub fn new(label: &str, kind: KeyKind, weight: f32) -> Key {
        Key {
            label: label.to_string(),
            kind,
            weight,
        }
    }

    fn ch(c: char) -> Key {
        Key::new(&c.to_string(), KeyKind::Char, 1.0)
    }
}

fn chars(s: &str) -> Vec<Key> {
    s.chars().map(Key::ch).collect()
}

fn spacer(weight: f32) -> Key {
    Key::new("", KeyKind::Spacer, weight)
}

fn backspace() -> Key {
    Key::new("⌫", KeyKind::Backspace, 1.5)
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

/// Буквы. Сумма весов в каждом ряду = 10.
pub fn letters() -> Vec<Vec<Key>> {
    let mut row2 = vec![spacer(0.5)];
    row2.extend(chars("asdfghjkl"));
    row2.push(spacer(0.5));

    let mut row3 = vec![Key::new("⇧", KeyKind::Shift, 1.5)];
    row3.extend(chars("zxcvbnm"));
    row3.push(backspace());

    vec![
        chars("qwertyuiop"),
        row2,
        row3,
        bottom_row("?123", KeyKind::ToSymbols),
    ]
}

/// Цифры и символы. Сумма весов в каждом ряду = 10.
pub fn symbols() -> Vec<Vec<Key>> {
    let mut row3 = vec![spacer(1.5)];
    row3.extend(chars("*\"':;!?"));
    row3.push(backspace());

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
    fn rows_sum_to_ten() {
        for row in letters().iter().chain(symbols().iter()) {
            assert!((sum(row) - 10.0).abs() < 1e-4, "ряд {:?}", row);
        }
    }

    #[test]
    fn four_rows_each() {
        assert_eq!(letters().len(), 4);
        assert_eq!(symbols().len(), 4);
    }
}
