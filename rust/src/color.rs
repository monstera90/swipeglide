// Версия: 1.1 (15.12)
//! Цвет клавиатуры: палитра из одного выбранного цвета и палитра выбора на экране настроек
//! (цветовой круг, слева от него бегунок яркости). От Android не зависит.

use crate::keyboard::{
    COLOR_BG, COLOR_HANDLE, COLOR_HINT, COLOR_KEY, COLOR_KEY_PRESSED, COLOR_KEY_SPECIAL,
    COLOR_TEXT, COLOR_TRAIL,
};

const WHITE: u32 = 0xFFFF_FFFF;
const BLACK: u32 = 0xFF00_0000;
/// Тёмный цвет подписей на светлой клавиатуре.
const DARK_TEXT: u32 = 0xFF20_2124;
/// Линия свайпа на светлой клавиатуре (обычная на ней плохо видна).
const DARK_TRAIL: u32 = 0xFF1E_88E5;
/// Яркость, с которой берётся первый цвет с круга, пока стоит стандартный (почти чёрный) цвет.
const FIRST_PICK_VALUE: f32 = 0.6;

/// Размеры палитры выбора в долях её высоты: ширина бегунка и промежуток до круга.
const SLIDER_W: f32 = 0.16;
const GAP: f32 = 0.12;

pub const PART_NONE: i32 = 0;
pub const PART_SLIDER: i32 = 1;
pub const PART_WHEEL: i32 = 2;

pub struct Palette {
    pub bg: u32,
    pub key: u32,
    pub special: u32,
    pub pressed: u32,
    pub text: u32,
    pub hint: u32,
    pub handle: u32,
    pub trail: u32,
}

fn channel(c: u32, shift: u32) -> f32 {
    ((c >> shift) & 0xFF) as f32 / 255.0
}

fn argb(r: f32, g: f32, b: f32) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    BLACK | (byte(r) << 16) | (byte(g) << 8) | byte(b)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let m = |s| channel(a, s) + (channel(b, s) - channel(a, s)) * t;
    argb(m(16), m(8), m(0))
}

fn luminance(c: u32) -> f32 {
    let lin = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(channel(c, 16)) + 0.7152 * lin(channel(c, 8)) + 0.0722 * lin(channel(c, 0))
}

/// На этом цвете тёмные подписи читаются лучше белых.
pub fn is_light(c: u32) -> bool {
    if c == 0 {
        return false;
    }
    let l = luminance(c) + 0.05;
    l / (luminance(DARK_TEXT) + 0.05) > 1.05 / l
}

/// Палитра клавиатуры; `theme` — выбранный цвет фона, 0 — стандартная.
pub fn palette(theme: u32) -> Palette {
    if theme == 0 {
        return Palette {
            bg: COLOR_BG,
            key: COLOR_KEY,
            special: COLOR_KEY_SPECIAL,
            pressed: COLOR_KEY_PRESSED,
            text: COLOR_TEXT,
            hint: COLOR_HINT,
            handle: COLOR_HANDLE,
            trail: COLOR_TRAIL,
        };
    }
    let toward = if is_light(theme) { BLACK } else { WHITE };
    let key = mix(theme, toward, 0.13);
    let light = is_light(key);
    let text = if light { DARK_TEXT } else { WHITE };
    Palette {
        bg: theme,
        key,
        special: mix(theme, toward, 0.06),
        pressed: mix(theme, toward, 0.28),
        text,
        hint: (text & 0x00FF_FFFF) | 0x9900_0000,
        handle: (text & 0x00FF_FFFF) | 0x9900_0000,
        trail: if light { DARK_TRAIL } else { COLOR_TRAIL },
    }
}

/// `h` — градусы 0…360, `s` и `v` — 0…1.
fn from_hsv(h: f32, s: f32, v: f32) -> u32 {
    let f = |n: f32| {
        let k = (n + h / 60.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    argb(f(5.0), f(3.0), f(1.0))
}

fn to_hsv(c: u32) -> (f32, f32, f32) {
    let (r, g, b) = (channel(c, 16), channel(c, 8), channel(c, 0));
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d <= 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if max > 0.0 { d / max } else { 0.0 }, max)
}

/// Состояние палитры выбора.
pub struct Picker {
    h: f32,
    s: f32,
    v: f32,
    /// Свой цвет ещё не выбран.
    standard: bool,
}

/// Левый край круга и его радиус (px) при высоте палитры `height`.
fn wheel(height: f32) -> (f32, f32) {
    (height * (SLIDER_W + GAP), height / 2.0)
}

impl Picker {
    pub const fn new() -> Picker {
        Picker {
            h: 0.0,
            s: 0.0,
            v: 0.0,
            standard: true,
        }
    }

    /// Показать сохранённый цвет (0 — стандартный).
    pub fn set(&mut self, color: u32) {
        self.standard = color == 0;
        let (h, s, v) = to_hsv(if self.standard { COLOR_BG } else { color });
        self.h = h;
        self.s = s;
        self.v = v;
    }

    /// Что под пальцем: бегунок, круг или ничего.
    pub fn hit(&self, x: f32, y: f32, height: f32) -> i32 {
        let (left, r) = wheel(height);
        if x >= 0.0 && x <= height * (SLIDER_W + GAP / 2.0) && y >= 0.0 && y <= height {
            PART_SLIDER
        } else if (x - left - r).hypot(y - r) <= r * 1.05 {
            PART_WHEEL
        } else {
            PART_NONE
        }
    }

    /// Палец ведёт по части `part`: новый цвет.
    pub fn drag(&mut self, part: i32, x: f32, y: f32, height: f32) -> u32 {
        if part == PART_SLIDER {
            self.v = (1.0 - y / height).clamp(0.0, 1.0);
        } else {
            let (left, r) = wheel(height);
            let (dx, dy) = (x - left - r, y - r);
            self.h = dy.atan2(dx).to_degrees().rem_euclid(360.0);
            self.s = (dx.hypot(dy) / r).min(1.0);
            if self.standard {
                self.v = FIRST_PICK_VALUE;
            }
        }
        self.standard = false;
        from_hsv(self.h, self.s, self.v)
    }

    /// Картинка палитры: пиксели ARGB по строкам. Края круга, бегунка и кольца сглажены
    /// (прозрачность на границе), поэтому картинку нужно считать в полном размере, без растяжения.
    pub fn pixels(&self, width: usize, height: usize) -> Vec<i32> {
        let mut out = vec![0i32; width * height];
        let hf = height as f32;
        let (left, r) = wheel(hf);
        let slider = hf * SLIDER_W;
        let line = (hf * 0.012).max(1.0);
        let ring = hf * 0.045;
        let angle = self.h.to_radians();
        let mx = left + r + angle.cos() * self.s * r;
        let my = r + angle.sin() * self.s * r;
        let level = ((1.0 - self.v) * hf).clamp(line * 2.0, hf - line * 2.0);
        for (i, px) in out.iter_mut().enumerate() {
            let (x, y) = ((i % width) as f32 + 0.5, (i / width) as f32 + 0.5);
            let mut acc = Acc::new();
            // Бегунок яркости.
            let in_slider = cover(x - slider);
            if in_slider > 0.0 {
                acc.over(from_hsv(self.h, self.s, 1.0 - y / hf), in_slider);
                let d = (y - level).abs();
                acc.over(BLACK, in_slider * edge(line * 2.0 - d));
                acc.over(WHITE, in_slider * edge(line - d));
            }
            // Цветовой круг и кольцо выбранного цвета.
            let (dx, dy) = (x - left - r, y - r);
            let dist = dx.hypot(dy);
            let in_wheel = cover(dist - r);
            if in_wheel > 0.0 {
                let hue = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                acc.over(from_hsv(hue, (dist / r).min(1.0), 1.0), in_wheel);
            }
            let d = (x - mx).hypot(y - my) - ring;
            acc.over(BLACK, edge(line * 2.0 - d) * edge(d + line));
            acc.over(WHITE, edge(line - d.abs()));
            *px = acc.argb() as i32;
        }
        out
    }
}

/// Доля пикселя под фигурой, чья граница в `d` пикселях от его центра (d < 0 — внутри).
fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Доля пикселя под полосой: `margin` — расстояние от центра пикселя до края полосы внутрь.
fn edge(margin: f32) -> f32 {
    (margin + 0.5).clamp(0.0, 1.0)
}

/// Накопление слоёв пикселя с прозрачностью (цвета с предумноженной альфой).
struct Acc {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Acc {
    fn new() -> Acc {
        Acc {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }
    }

    /// Положить поверх цвет `c` с долей покрытия `alpha`.
    fn over(&mut self, c: u32, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let keep = 1.0 - alpha;
        self.r = channel(c, 16) * alpha + self.r * keep;
        self.g = channel(c, 8) * alpha + self.g * keep;
        self.b = channel(c, 0) * alpha + self.b * keep;
        self.a = alpha + self.a * keep;
    }

    fn argb(&self) -> u32 {
        if self.a <= 0.0 {
            return 0;
        }
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        (byte(self.a) << 24)
            | (byte(self.r / self.a) << 16)
            | (byte(self.g / self.a) << 8)
            | byte(self.b / self.a)
    }
}

impl Default for Picker {
    fn default() -> Picker {
        Picker::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_palette_is_unchanged() {
        let p = palette(0);
        assert_eq!((p.bg, p.key, p.text), (COLOR_BG, COLOR_KEY, COLOR_TEXT));
    }

    #[test]
    fn text_contrasts_with_theme() {
        assert_eq!(palette(WHITE).text, DARK_TEXT);
        assert_eq!(palette(BLACK).text, WHITE);
    }

    #[test]
    fn hsv_roundtrip() {
        for c in [0xFFFF_0000, 0xFF00_FF00, 0xFF12_3456, COLOR_BG] {
            let (h, s, v) = to_hsv(c);
            assert_eq!(from_hsv(h, s, v), c);
        }
    }

    #[test]
    fn slider_is_left_of_wheel() {
        let mut p = Picker::new();
        p.set(0xFFFF_0000);
        assert_eq!(p.hit(5.0, 50.0, 100.0), PART_SLIDER);
        assert_eq!(p.hit(78.0, 50.0, 100.0), PART_WHEEL);
        assert_eq!(p.drag(PART_SLIDER, 5.0, 100.0, 100.0), BLACK);
    }

    #[test]
    fn picker_edges_are_smooth() {
        let mut p = Picker::new();
        p.set(0xFFFF_0000);
        let (w, h) = (256usize, 200usize);
        let px = p.pixels(w, h);
        // На границе круга есть частично прозрачные пиксели, а не только 0 или 255.
        let partial = px.iter().filter(|&&c| {
            let a = ((c as u32) >> 24) & 0xFF;
            a > 0 && a < 255
        });
        assert!(partial.count() > 100);
        // Углы картинки прозрачны, центр круга непрозрачен.
        assert_eq!((px[w * h - 1] as u32) >> 24, 0);
        assert_eq!((px[(h / 2) * w + w / 2] as u32) >> 24, 255);
    }
}
