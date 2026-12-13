//! Состояние и логика клавиатуры без зависимостей от Android:
//! геометрия клавиш, мультитач, Shift (однократный / Caps), переключение
//! буквы/символы, повтор Backspace, действие клавиши Enter.
//!
//! Ввод — это вызовы `touch` / `tick`, вывод — список [`Effect`] (что отправить
//! в поле ввода) и [`Frame`] (что нарисовать). Android-слой в `android.rs`
//! только исполняет эффекты и рисует кадр.
//!
//! Задел под glide-ввод: в `TouchAction::Move` палец, ушедший с клавиши,
//! сейчас просто отменяет нажатие. Именно здесь позже собирается траектория жеста.

use crate::layout::{self, Key, KeyKind};

pub const KEYCODE_ENTER: i32 = 66;
pub const KEYCODE_DEL: i32 = 67;

const IME_MASK_ACTION: i32 = 0x0000_00ff;
const IME_FLAG_NO_ENTER_ACTION: i32 = 0x4000_0000;
const IME_ACTION_UNSPECIFIED: i32 = 0;
const IME_ACTION_NONE: i32 = 1;
const IME_ACTION_GO: i32 = 2;
const IME_ACTION_SEARCH: i32 = 3;
const IME_ACTION_SEND: i32 = 4;
const IME_ACTION_NEXT: i32 = 5;
const IME_ACTION_DONE: i32 = 6;

pub const REPEAT_DELAY_MS: i64 = 400;
pub const REPEAT_INTERVAL_MS: i64 = 50;

pub const COLOR_BG: u32 = 0xFF20_2124;
pub const COLOR_KEY: u32 = 0xFF3C_4043;
pub const COLOR_KEY_SPECIAL: u32 = 0xFF2D_2F31;
pub const COLOR_KEY_PRESSED: u32 = 0xFF5F_6368;
pub const COLOR_KEY_ACCENT: u32 = 0xFF1E_88E5;
pub const COLOR_TEXT: u32 = 0xFFFF_FFFF;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
    pub fn center_x(&self) -> f32 {
        (self.left + self.right) / 2.0
    }
    pub fn center_y(&self) -> f32 {
        (self.top + self.bottom) / 2.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shift {
    Off,
    Once,
    Caps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchAction {
    Down,
    Up,
    Move,
    Cancel,
}

/// Что нужно сделать снаружи.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Вставить текст в поле ввода.
    Commit(String),
    /// Отправить нажатие системной клавиши (KeyEvent.KEYCODE_*).
    SendKey(i32),
    /// Выполнить действие редактора (Go / Search / Send / Next / Done).
    EditorAction(i32),
    /// Тактильный отклик.
    Haptic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub invalidate: bool,
    pub start_tick: bool,
}

pub struct DrawKey {
    pub rect: Rect,
    pub color: u32,
    pub label: String,
    /// Мелкий шрифт (подписи длиннее одного символа).
    pub small: bool,
}

pub struct Frame {
    pub width: f32,
    pub height: f32,
    pub bg: u32,
    pub text_color: u32,
    pub corner: f32,
    pub big_text: f32,
    pub small_text: f32,
    pub keys: Vec<DrawKey>,
}

struct KeyRect {
    key: Key,
    rect: Rect,
    hit: Rect,
}

pub struct Keyboard {
    density: f32,
    sp: f32,
    width: f32,
    height: f32,
    bottom_inset: f32,
    symbols: bool,
    shift: Shift,
    ime_options: i32,
    letters: Vec<Vec<Key>>,
    symbol_rows: Vec<Vec<Key>>,
    rects: Vec<KeyRect>,
    /// (id пальца, индекс в `rects`)
    pressed: Vec<(i32, usize)>,
    repeat_pointer: Option<i32>,
    repeat_due: i64,
}

impl Keyboard {
    /// `density` — dp→px, `sp` — sp→px (с учётом масштаба шрифта).
    pub fn new(density: f32, sp: f32) -> Keyboard {
        Keyboard {
            density,
            sp,
            width: 0.0,
            height: 0.0,
            bottom_inset: 0.0,
            symbols: false,
            shift: Shift::Off,
            ime_options: IME_FLAG_NO_ENTER_ACTION,
            letters: layout::letters(),
            symbol_rows: layout::symbols(),
            rects: Vec::new(),
            pressed: Vec::new(),
            repeat_pointer: None,
            repeat_due: 0,
        }
    }

    fn row_height(&self) -> f32 {
        52.0 * self.density
    }
    fn gap(&self) -> f32 {
        3.0 * self.density
    }
    fn corner(&self) -> f32 {
        6.0 * self.density
    }
    fn v_pad(&self) -> f32 {
        4.0 * self.density
    }

    /// Полная высота view: ряды + отступы + системная навигационная панель.
    pub fn height_px(&self) -> i32 {
        (self.row_height() * self.letters.len() as f32 + self.v_pad() * 2.0 + self.bottom_inset)
            as i32
    }

    /// Высота системной навигационной панели. `true`, если значение изменилось.
    pub fn set_inset(&mut self, inset: i32) -> bool {
        let v = inset.max(0) as f32;
        if (v - self.bottom_inset).abs() < f32::EPSILON {
            return false;
        }
        self.bottom_inset = v;
        true
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
        self.rebuild_rects();
    }

    /// Сброс при начале ввода в новом поле.
    pub fn reset(&mut self, ime_options: i32) {
        self.stop_repeat();
        self.symbols = false;
        self.shift = Shift::Off;
        self.ime_options = ime_options;
        self.rebuild_rects();
    }

    fn rebuild_rects(&mut self) {
        self.pressed.clear();
        let mut out: Vec<KeyRect> = Vec::new();
        if self.width > 0.0 {
            let rh = self.row_height();
            let gap = self.gap();
            let rows = if self.symbols {
                &self.symbol_rows
            } else {
                &self.letters
            };
            for (r, row) in rows.iter().enumerate() {
                let total: f32 = row.iter().map(|k| k.weight).sum();
                let unit = self.width / total;
                let top = self.v_pad() + r as f32 * rh;
                let mut x = 0.0f32;
                for key in row {
                    let w = unit * key.weight;
                    if key.kind != KeyKind::Spacer {
                        out.push(KeyRect {
                            key: key.clone(),
                            hit: Rect {
                                left: x,
                                top,
                                right: x + w,
                                bottom: top + rh,
                            },
                            rect: Rect {
                                left: x + gap / 2.0,
                                top: top + gap / 2.0,
                                right: x + w - gap / 2.0,
                                bottom: top + rh - gap / 2.0,
                            },
                        });
                    }
                    x += w;
                }
            }
        }
        self.rects = out;
    }

    fn label_for(&self, key: &Key) -> String {
        match key.kind {
            KeyKind::Char => {
                if self.shift != Shift::Off && !self.symbols {
                    key.label.to_uppercase()
                } else {
                    key.label.clone()
                }
            }
            KeyKind::Enter => self.enter_label().to_string(),
            KeyKind::Space => "SwipeGlide".to_string(),
            KeyKind::Shift => {
                if self.shift == Shift::Caps {
                    "⇪".to_string()
                } else {
                    "⇧".to_string()
                }
            }
            _ => key.label.clone(),
        }
    }

    fn enter_label(&self) -> &'static str {
        if self.ime_options & IME_FLAG_NO_ENTER_ACTION != 0 {
            return "⏎";
        }
        match self.ime_options & IME_MASK_ACTION {
            IME_ACTION_GO => "Go",
            IME_ACTION_SEARCH => "Search",
            IME_ACTION_SEND => "Send",
            IME_ACTION_NEXT => "Next",
            IME_ACTION_DONE => "Done",
            _ => "⏎",
        }
    }

    fn enter_effect(&self) -> Effect {
        let no_enter_action = self.ime_options & IME_FLAG_NO_ENTER_ACTION != 0;
        let action = self.ime_options & IME_MASK_ACTION;
        if no_enter_action || action == IME_ACTION_NONE || action == IME_ACTION_UNSPECIFIED {
            Effect::SendKey(KEYCODE_ENTER)
        } else {
            Effect::EditorAction(action)
        }
    }

    /// Всё, что нужно нарисовать.
    pub fn frame(&self) -> Frame {
        let keys = self
            .rects
            .iter()
            .enumerate()
            .map(|(idx, kr)| {
                let is_pressed = self.pressed.iter().any(|p| p.1 == idx);
                let color = if is_pressed {
                    COLOR_KEY_PRESSED
                } else if kr.key.kind == KeyKind::Shift && self.shift != Shift::Off {
                    COLOR_KEY_ACCENT
                } else if matches!(kr.key.kind, KeyKind::Char | KeyKind::Space) {
                    COLOR_KEY
                } else {
                    COLOR_KEY_SPECIAL
                };
                let label = self.label_for(&kr.key);
                let small = label.chars().count() > 1;
                DrawKey {
                    rect: kr.rect,
                    color,
                    label,
                    small,
                }
            })
            .collect();
        Frame {
            width: self.width,
            height: self.height,
            bg: COLOR_BG,
            text_color: COLOR_TEXT,
            corner: self.corner(),
            big_text: 20.0 * self.sp,
            small_text: 14.0 * self.sp,
            keys,
        }
    }

    fn key_at(&self, x: f32, y: f32) -> Option<usize> {
        self.rects.iter().position(|kr| kr.hit.contains(x, y))
    }

    /// Одно касание одного пальца. `now` — время события в мс (uptime).
    pub fn touch(
        &mut self,
        action: TouchAction,
        id: i32,
        x: f32,
        y: f32,
        now: i64,
        fx: &mut Vec<Effect>,
    ) -> Outcome {
        let mut out = Outcome::default();
        match action {
            TouchAction::Down => {
                if let Some(idx) = self.key_at(x, y) {
                    self.pressed.retain(|p| p.0 != id);
                    self.pressed.push((id, idx));
                    fx.push(Effect::Haptic);
                    if self.rects[idx].key.kind == KeyKind::Backspace {
                        fx.push(Effect::SendKey(KEYCODE_DEL));
                        self.repeat_pointer = Some(id);
                        self.repeat_due = now + REPEAT_DELAY_MS;
                        out.start_tick = true;
                    }
                    out.invalidate = true;
                }
            }
            TouchAction::Move => {
                if let Some(pos) = self.pressed.iter().position(|p| p.0 == id) {
                    let current = self.key_at(x, y);
                    if current != Some(self.pressed[pos].1) {
                        self.pressed.remove(pos);
                        if self.repeat_pointer == Some(id) {
                            self.stop_repeat();
                        }
                        out.invalidate = true;
                    }
                }
            }
            TouchAction::Up => {
                if self.repeat_pointer == Some(id) {
                    self.stop_repeat();
                }
                if let Some(pos) = self.pressed.iter().position(|p| p.0 == id) {
                    let (_, idx) = self.pressed.remove(pos);
                    if self.rects[idx].key.kind != KeyKind::Backspace {
                        self.key_up(idx, fx);
                    }
                    out.invalidate = true;
                }
            }
            TouchAction::Cancel => {
                self.stop_repeat();
                self.pressed.clear();
                out.invalidate = true;
            }
        }
        out
    }

    /// Вызывается по таймеру, пока есть повтор. `true` — таймер нужен и дальше.
    pub fn tick(&mut self, now: i64, fx: &mut Vec<Effect>) -> bool {
        if self.repeat_pointer.is_none() {
            return false;
        }
        if now >= self.repeat_due {
            fx.push(Effect::SendKey(KEYCODE_DEL));
            self.repeat_due = now + REPEAT_INTERVAL_MS;
        }
        true
    }

    fn key_up(&mut self, idx: usize, fx: &mut Vec<Effect>) {
        let kind = self.rects[idx].key.kind;
        match kind {
            KeyKind::Char => {
                let text = self.label_for(&self.rects[idx].key);
                fx.push(Effect::Commit(text));
                if self.shift == Shift::Once {
                    self.shift = Shift::Off;
                }
            }
            KeyKind::Space => fx.push(Effect::Commit(" ".to_string())),
            KeyKind::Enter => fx.push(self.enter_effect()),
            KeyKind::Shift => {
                self.shift = match self.shift {
                    Shift::Off => Shift::Once,
                    Shift::Once => Shift::Caps,
                    Shift::Caps => Shift::Off,
                };
            }
            KeyKind::ToSymbols => {
                self.symbols = true;
                self.rebuild_rects();
            }
            KeyKind::ToLetters => {
                self.symbols = false;
                self.rebuild_rects();
            }
            KeyKind::Backspace | KeyKind::Spacer => {}
        }
    }

    fn stop_repeat(&mut self) {
        self.repeat_pointer = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kb() -> Keyboard {
        let mut k = Keyboard::new(1.0, 1.0);
        k.reset(0);
        let h = k.height_px() as f32;
        k.resize(1000.0, h);
        k
    }

    fn center(k: &Keyboard, label: &str) -> (f32, f32) {
        let kr = k
            .rects
            .iter()
            .find(|r| r.key.label == label)
            .expect("такой клавиши нет");
        (kr.hit.center_x(), kr.hit.center_y())
    }

    fn tap(k: &mut Keyboard, label: &str) -> Vec<Effect> {
        let (x, y) = center(k, label);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Up, 1, x, y, 10, &mut fx);
        fx
    }

    fn commit(s: &str) -> Effect {
        Effect::Commit(s.to_string())
    }

    #[test]
    fn plain_char() {
        let mut k = kb();
        assert!(tap(&mut k, "q").contains(&commit("q")));
    }

    #[test]
    fn shift_once_then_back() {
        let mut k = kb();
        tap(&mut k, "⇧");
        assert!(tap(&mut k, "q").contains(&commit("Q")));
        assert!(tap(&mut k, "q").contains(&commit("q")));
    }

    #[test]
    fn caps_stays_until_third_tap() {
        let mut k = kb();
        tap(&mut k, "⇧");
        tap(&mut k, "⇧");
        assert!(tap(&mut k, "q").contains(&commit("Q")));
        assert!(tap(&mut k, "w").contains(&commit("W")));
    }

    #[test]
    fn symbols_roundtrip() {
        let mut k = kb();
        tap(&mut k, "?123");
        assert!(tap(&mut k, "1").contains(&commit("1")));
        tap(&mut k, "ABC");
        assert!(tap(&mut k, "q").contains(&commit("q")));
    }

    #[test]
    fn space_commits_space() {
        let mut k = kb();
        assert!(tap(&mut k, " ").contains(&commit(" ")));
    }

    #[test]
    fn backspace_repeats_until_release() {
        let mut k = kb();
        let (x, y) = center(&k, "⌫");
        let mut fx = Vec::new();
        let out = k.touch(TouchAction::Down, 7, x, y, 1000, &mut fx);
        assert!(out.start_tick);
        assert_eq!(fx.iter().filter(|e| **e == Effect::SendKey(KEYCODE_DEL)).count(), 1);

        fx.clear();
        assert!(k.tick(1100, &mut fx));
        assert!(fx.is_empty(), "до задержки повтора ничего нет");

        assert!(k.tick(1400, &mut fx));
        assert_eq!(fx, vec![Effect::SendKey(KEYCODE_DEL)]);

        fx.clear();
        k.touch(TouchAction::Up, 7, x, y, 1450, &mut fx);
        assert!(!k.tick(1500, &mut fx));
        assert!(fx.is_empty());
    }

    #[test]
    fn moving_off_key_cancels() {
        let mut k = kb();
        let (x, y) = center(&k, "q");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Move, 1, x, y + 200.0, 5, &mut fx);
        k.touch(TouchAction::Up, 1, x, y + 200.0, 10, &mut fx);
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_))));
    }

    #[test]
    fn multitouch_two_keys() {
        let mut k = kb();
        let (qx, qy) = center(&k, "q");
        let (wx, wy) = center(&k, "w");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, qx, qy, 0, &mut fx);
        k.touch(TouchAction::Down, 2, wx, wy, 1, &mut fx);
        k.touch(TouchAction::Up, 1, qx, qy, 2, &mut fx);
        k.touch(TouchAction::Up, 2, wx, wy, 3, &mut fx);
        assert!(fx.contains(&commit("q")));
        assert!(fx.contains(&commit("w")));
    }

    #[test]
    fn enter_default_sends_key() {
        let mut k = kb();
        assert!(tap(&mut k, "⏎").contains(&Effect::SendKey(KEYCODE_ENTER)));
    }

    #[test]
    fn enter_search_action_and_label() {
        let mut k = kb();
        k.reset(IME_ACTION_SEARCH);
        assert_eq!(k.enter_label(), "Search");
        assert!(tap(&mut k, "⏎").contains(&Effect::EditorAction(IME_ACTION_SEARCH)));
    }

    #[test]
    fn no_enter_action_flag_forces_newline() {
        let mut k = kb();
        k.reset(IME_ACTION_SEARCH | IME_FLAG_NO_ENTER_ACTION);
        assert_eq!(k.enter_label(), "⏎");
        assert!(tap(&mut k, "⏎").contains(&Effect::SendKey(KEYCODE_ENTER)));
    }

    #[test]
    fn height_includes_inset() {
        let mut k = Keyboard::new(2.0, 2.0);
        let base = k.height_px();
        assert!(k.set_inset(100));
        assert_eq!(k.height_px(), base + 100);
        assert!(!k.set_inset(100));
    }
}
