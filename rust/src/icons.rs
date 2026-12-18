// Версия: 3.0 (18.12)
//! Значки кнопок меню настроек, нарисованные в пикселях (без шрифтов и картинок из ресурсов):
//! шестерёнка «Настройки клавиатуры» в цветном «эмодзи»-стиле, кнопка плавающего режима и тонкие
//! контурные значки остальных кнопок (кисточка, слова, буфер обмена, фразы, смайлики, обновление).
//! Значок плавающего режима один на оба состояния — приподнятая над краем узкая клавиатура с
//! ручкой сверху; включён режим или нет, видно по подсветке кнопки, а не по картинке.
//! Каждая функция возвращает квадрат `size`×`size` пикселей ARGB (не премультиплицированных,
//! по строкам); край сглаживается по расстоянию до контура. От Android не зависит.

use std::f32::consts::{FRAC_1_SQRT_2, PI};

/// Зубцов у шестерёнки.
const GEAR_TEETH: u32 = 8;

/// Доля пикселя, закрытая фигурой, по расстоянию `d` (px, внутри — меньше нуля) от центра пикселя до контура.
fn coverage(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Расстояние до скруглённого прямоугольника с центром (`cx`, `cy`), полуразмерами `hw`, `hh` и радиусом `r`.
fn sd_rrect(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (x - cx).abs() - (hw - r);
    let qy = (y - cy).abs() - (hh - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Расстояние до отрезка (`ax`, `ay`)–(`bx`, `by`).
fn sd_segment(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (px, py) = (x - ax, y - ay);
    let (dx, dy) = (bx - ax, by - ay);
    let h = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - dx * h).hypot(py - dy * h)
}

/// Смесь двух непрозрачных цветов: `t` = 0 — `a`, 1 — `b`.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let from = ((a >> shift) & 0xFF) as f32;
        let to = ((b >> shift) & 0xFF) as f32;
        (from + (to - from) * t).round() as u32
    };
    0xFF00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// Холст: пиксели с премультиплицированным альфа-каналом (r, g, b, a в долях единицы).
struct Canvas {
    n: usize,
    buf: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(n: usize) -> Self {
        Canvas {
            n,
            buf: vec![[0.0; 4]; n * n],
        }
    }

    /// Залить фигуру: `sdf(x, y)` — расстояние до контура (внутри — меньше нуля), `color(x, y)` — цвет ARGB.
    fn fill<S, C>(&mut self, sdf: S, color: C)
    where
        S: Fn(f32, f32) -> f32,
        C: Fn(f32, f32) -> u32,
    {
        for yi in 0..self.n {
            for xi in 0..self.n {
                let x = xi as f32 + 0.5;
                let y = yi as f32 + 0.5;
                let c = coverage(sdf(x, y));
                if c <= 0.0 {
                    continue;
                }
                let col = color(x, y);
                let a = ((col >> 24) & 0xFF) as f32 / 255.0 * c;
                let src = [
                    ((col >> 16) & 0xFF) as f32 / 255.0,
                    ((col >> 8) & 0xFF) as f32 / 255.0,
                    (col & 0xFF) as f32 / 255.0,
                ];
                let p = &mut self.buf[yi * self.n + xi];
                for i in 0..3 {
                    p[i] = src[i] * a + p[i] * (1.0 - a);
                }
                p[3] = a + p[3] * (1.0 - a);
            }
        }
    }

    /// Пиксели ARGB без премультипликации, по строкам.
    fn into_pixels(self) -> Vec<i32> {
        self.buf
            .iter()
            .map(|p| {
                let a = p[3];
                if a <= 0.0 {
                    return 0;
                }
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
                let argb =
                    (byte(a) << 24) | (byte(p[0] / a) << 16) | (byte(p[1] / a) << 8) | byte(p[2] / a);
                argb as i32
            })
            .collect()
    }
}

/// Шестерёнка «Настройки»: восемь зубцов, отверстие по центру (сквозь него видна клавиша),
/// цвет — как у подписей клавиш.
pub fn gear(size: usize, ink: u32) -> Vec<i32> {
    let s = size as f32;
    let mut canvas = Canvas::new(size);
    let (cx, cy) = (s / 2.0, s / 2.0);
    let body = 0.34 * s;
    let hole = 0.13 * s;
    let step = 2.0 * PI / GEAR_TEETH as f32;
    // Зубец один: угол сворачивается в сектор шириной в один шаг, и точка попадает в «первый» зубец.
    let sd = |x: f32, y: f32| -> f32 {
        let dx = x - cx;
        let dy = y - cy;
        let rho = dx.hypot(dy);
        let folded = (dy.atan2(dx) + step / 2.0).rem_euclid(step) - step / 2.0;
        let tooth = sd_rrect(
            rho * folded.cos(),
            rho * folded.sin(),
            0.38 * s,
            0.0,
            0.08 * s,
            0.10 * s,
            0.03 * s,
        );
        (rho - body).min(tooth).max(hole - rho)
    };
    canvas.fill(&sd, |_, _| ink);
    canvas.into_pixels()
}

/// Кнопка плавающего режима: экран телефона и приподнятая над нижним краем узкая клавиатура
/// с ручкой сверху цветом `ink`. Значок один на оба состояния режима: включён он или нет,
/// показывает цвет кнопки (подсвечена — включён).
pub fn float_toggle(size: usize, ink: u32) -> Vec<i32> {
    let s = size as f32;
    let mut canvas = Canvas::new(size);
    // Контур экрана.
    let line = 0.06 * s;
    canvas.fill(
        |x, y| sd_rrect(x, y, 0.5 * s, 0.5 * s, 0.27 * s, 0.38 * s, 0.07 * s).abs() - line / 2.0,
        |_, _| ink,
    );
    // Панель клавиатуры (доли размера): узкая и приподнятая над нижним краем экрана.
    let (x0, y0, x1, y1) = (0.32f32, 0.45f32, 0.68f32, 0.71f32);
    // Клавиши — сетка 4 × 3 внутри панели.
    let cw = (x1 - x0) * s / 4.0;
    let ch = (y1 - y0) * s / 3.0;
    let left = x0 * s;
    let top = y0 * s;
    let gap = 0.012 * s;
    canvas.fill(
        |x, y| {
            let lx = (x - left).rem_euclid(cw) - cw / 2.0;
            let ly = (y - top).rem_euclid(ch) - ch / 2.0;
            let key = sd_rrect(lx, ly, 0.0, 0.0, cw / 2.0 - gap, ch / 2.0 - gap, 0.012 * s);
            let panel = sd_rrect(
                x,
                y,
                (x0 + x1) / 2.0 * s,
                (y0 + y1) / 2.0 * s,
                (x1 - x0) / 2.0 * s,
                (y1 - y0) / 2.0 * s,
                0.0,
            );
            key.max(panel)
        },
        |_, _| ink,
    );
    // Ручка, за которую плавающую панель тянут.
    canvas.fill(
        |x, y| sd_rrect(x, y, 0.5 * s, 0.385 * s, 0.075 * s, 0.016 * s, 0.016 * s),
        |_, _| ink,
    );
    canvas.into_pixels()
}

/// Кнопка «Проверить обновления»: стрелка вниз над лотком (значок загрузки) цветом `ink`.
pub fn update(size: usize, ink: u32) -> Vec<i32> {
    let s = size as f32;
    let mut canvas = Canvas::new(size);
    let half = 0.04 * s;
    // Отрезки в долях размера: стебель, наконечник стрелки и лоток из трёх звеньев.
    let segments = [
        (0.50f32, 0.16f32, 0.50f32, 0.60f32),
        (0.50, 0.64, 0.30, 0.44),
        (0.50, 0.64, 0.70, 0.44),
        (0.22, 0.70, 0.22, 0.84),
        (0.22, 0.84, 0.78, 0.84),
        (0.78, 0.84, 0.78, 0.70),
    ];
    canvas.fill(
        |x, y| {
            segments
                .iter()
                .map(|&(ax, ay, bx, by)| sd_segment(x, y, ax * s, ay * s, bx * s, by * s))
                .fold(f32::MAX, f32::min)
                - half
        },
        |_, _| ink,
    );
    canvas.into_pixels()
}

/// Толщина линии простых контурных значков ряда ИИ-кнопок (половина, в долях размера): тонкая,
/// чтобы значки не тяжелели рядом с буквами подписей.
const LINE_HALF: f32 = 0.036;

/// Расстояние до контура (линии толщиной `2 * half`) скруглённого прямоугольника.
fn outline(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, half: f32) -> f32 {
    sd_rrect(x, y, cx, cy, hw, hh, r).abs() - half
}

/// Расстояние до ближайшего из отрезков (в долях размера `s`), линия толщиной `2 * half`.
fn lines(x: f32, y: f32, s: f32, segments: &[(f32, f32, f32, f32)], half: f32) -> f32 {
    segments
        .iter()
        .map(|&(ax, ay, bx, by)| sd_segment(x, y, ax * s, ay * s, bx * s, by * s))
        .fold(f32::MAX, f32::min)
        - half
}

/// Кнопка «Буфер обмена»: планшет с зажимом сверху и двумя строками текста, цветом `ink`.
pub fn clipboard(size: usize, ink: u32) -> Vec<i32> {
    let s = size as f32;
    let mut canvas = Canvas::new(size);
    let half = LINE_HALF * s;
    // Планшет — контур; зажим — закрашенная плашка, лежащая на верхнем крае.
    canvas.fill(
        |x, y| {
            let board = outline(x, y, 0.5 * s, 0.56 * s, 0.28 * s, 0.34 * s, 0.07 * s, half);
            let clip = sd_rrect(x, y, 0.5 * s, 0.22 * s, 0.14 * s, 0.075 * s, 0.035 * s);
            let text = lines(
                x,
                y,
                s,
                &[(0.36, 0.50, 0.64, 0.50), (0.36, 0.68, 0.56, 0.68)],
                half,
            );
            board.min(clip).min(text)
        },
        |_, _| ink,
    );
    canvas.into_pixels()
}

/// Кнопка «Частые фразы» (шаблоны): облачко с хвостиком и двумя строками текста, цветом `ink`.
pub fn phrases(size: usize, ink: u32) -> Vec<i32> {
    let s = size as f32;
    let mut canvas = Canvas::new(size);
    let half = LINE_HALF * s;
    canvas.fill(
        |x, y| {
            let bubble = outline(x, y, 0.5 * s, 0.44 * s, 0.36 * s, 0.26 * s, 0.09 * s, half);
            let tail = lines(
                x,
                y,
                s,
                &[(0.30, 0.68, 0.26, 0.88), (0.26, 0.88, 0.48, 0.70)],
                half,
            );
            let text = lines(
                x,
                y,
                s,
                &[(0.30, 0.37, 0.70, 0.37), (0.30, 0.52, 0.56, 0.52)],
                half,
            );
            bubble.min(tail).min(text)
        },
        |_, _| ink,
    );
    canvas.into_pixels()
}

/// Расстояние до дуги окружности (центр (`cx`, `cy`), радиус `r`), раскрытой вправо: углы от `-a` до `a`
/// (радианы, от направления «вправо»). За концами дуги — расстояние до ближайшего конца.
fn sd_arc(x: f32, y: f32, cx: f32, cy: f32, r: f32, a: f32) -> f32 {
    let (dx, dy) = (x - cx, y - cy);
    if dy.atan2(dx).abs() <= a {
        (dx.hypot(dy) - r).abs()
    } else {
        let (ex, ey) = (cx + r * a.cos(), cy + r * a.sin());
        (x - ex).hypot(y - ey).min((x - ex).hypot(y + ey - 2.0 * cy))
    }
}

/// Кнопка «Смайлики»: нарисованные символы «:)» цветом `ink` — двоеточие из двух точек и скобка-дуга.
/// Скобка высокая и пологая, как обычная «)»: во всю высоту двоеточия и шире него.
pub fn smile(size: usize, ink: u32) -> Vec<i32> {
    let s = size as f32;
    let mut canvas = Canvas::new(size);
    let half = LINE_HALF * s;
    canvas.fill(
        |x, y| {
            let dot = |cx: f32, cy: f32| (x - cx * s).hypot(y - cy * s) - half * 1.25;
            let colon = dot(0.24, 0.40).min(dot(0.24, 0.62));
            let bracket = sd_arc(x, y, 0.40 * s, 0.51 * s, 0.40 * s, PI / 4.0) - half;
            colon.min(bracket)
        },
        |_, _| ink,
    );
    canvas.into_pixels()
}

/// Расстояние до «неравной капсулы» с вертикальной осью: круг радиуса `r1` в начале координат и круг
/// радиуса `r2` в точке (0, `h`), соединённые общими касательными. `x` — поперёк оси, `y` — вдоль неё.
/// Нужна `|r1 - r2| < h`.
fn sd_tapered(x: f32, y: f32, r1: f32, r2: f32, h: f32) -> f32 {
    let x = x.abs();
    let b = (r1 - r2) / h;
    let a = (1.0 - b * b).sqrt();
    let k = -b * x + a * y;
    if k < 0.0 {
        x.hypot(y) - r1
    } else if k > a * h {
        x.hypot(y - h) - r2
    } else {
        a * x + b * y - r1
    }
}

/// Кнопка «Цвет клавиатуры»: кисточка по диагонали, кончиком вниз-влево, цветом `ink`. Ручка суживается
/// к концу и нарисована контуром, обойма — контуром, щетина — закрашена: пузатая у обоймы и острая на конце.
pub fn brush(size: usize, ink: u32) -> Vec<i32> {
    let s = size as f32;
    let mut canvas = Canvas::new(size);
    let half = LINE_HALF * s;
    canvas.fill(
        |x, y| {
            // Оси кисточки: `u` — вдоль неё от обоймы к кончику (вниз-влево), `v` — поперёк.
            // Начало — центр значка; поворот сохраняет расстояния, так что контуры остаются честными.
            let (dx, dy) = (x - 0.5 * s, y - 0.5 * s);
            let u = (dy - dx) * FRAC_1_SQRT_2;
            let v = (dx + dy) * FRAC_1_SQRT_2;
            // Ручка: от обоймы (u = 0) в сторону -u, сужается; у обоймы срезана по прямой.
            let handle = sd_tapered(v, -u, 0.070 * s, 0.050 * s, 0.41 * s).max(u).abs() - half;
            let ferrule = outline(u, v, 0.07 * s, 0.0, 0.07 * s, 0.085 * s, 0.02 * s, half);
            // Щетина: два звена — расширение до «пуза» и сужение до острия; сверху срезана по краю обоймы.
            let belly = sd_tapered(v, u - 0.14 * s, 0.082 * s, 0.112 * s, 0.13 * s);
            let point = sd_tapered(v, u - 0.27 * s, 0.112 * s, 0.012 * s, 0.21 * s);
            let bristles = belly.min(point).max(0.14 * s - u);
            handle.min(ferrule).min(bristles)
        },
        |_, _| ink,
    );
    canvas.into_pixels()
}

/// Кнопка «Слова» (личный словарь): раскрытая книга — два листа с корешком посередине и по две
/// строки текста на каждом, тонким контуром цветом `ink`.
pub fn book(size: usize, ink: u32) -> Vec<i32> {
    let s = size as f32;
    let mut canvas = Canvas::new(size);
    let half = LINE_HALF * s;
    canvas.fill(
        |x, y| {
            lines(
                x,
                y,
                s,
                &[
                    // Корешок и левый лист.
                    (0.50, 0.30, 0.50, 0.80),
                    (0.50, 0.30, 0.14, 0.22),
                    (0.14, 0.22, 0.14, 0.70),
                    (0.14, 0.70, 0.50, 0.80),
                    // Правый лист.
                    (0.50, 0.30, 0.86, 0.22),
                    (0.86, 0.22, 0.86, 0.70),
                    (0.86, 0.70, 0.50, 0.80),
                    // Строки текста.
                    (0.26, 0.40, 0.41, 0.43),
                    (0.26, 0.54, 0.41, 0.57),
                    (0.74, 0.40, 0.59, 0.43),
                    (0.74, 0.54, 0.59, 0.57),
                ],
                half,
            )
        },
        |_, _| ink,
    );
    canvas.into_pixels()
}

/// Перечёркивающая линия кнопки «З» (зачёркнутый): горизонтальная плашка `width`×`height` пикселей цветом `ink`
/// со скруглёнными концами. Рисуется отдельно: комбинирующий знак зачёркивания в шрифтах уезжает от буквы.
pub fn strike(width: usize, height: usize, ink: u32) -> Vec<i32> {
    let mut pixels = vec![0i32; width * height];
    let (w, h) = (width as f32, height as f32);
    let r = h / 2.0;
    for yi in 0..height {
        for xi in 0..width {
            let (x, y) = (xi as f32 + 0.5, yi as f32 + 0.5);
            let c = coverage(sd_rrect(x, y, w / 2.0, h / 2.0, w / 2.0, h / 2.0, r));
            if c > 0.0 {
                let a = ((((ink >> 24) & 0xFF) as f32) * c).round() as u32;
                pixels[yi * width + xi] = ((a << 24) | (ink & 0x00FF_FFFF)) as i32;
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: u32 = 0xFFFF_FFFF;

    fn alpha(p: i32) -> u32 {
        ((p as u32) >> 24) & 0xFF
    }

    #[test]
    fn icons_are_square_pixel_buffers() {
        assert_eq!(gear(64, INK).len(), 64 * 64);
        assert_eq!(float_toggle(48, INK).len(), 48 * 48);
        assert!(gear(0, INK).is_empty());
    }

    #[test]
    fn gear_has_a_hole_and_transparent_corners() {
        let n = 80;
        let px = gear(n, INK);
        assert_eq!(alpha(px[n / 2 * n + n / 2]), 0, "в центре отверстие");
        assert_eq!(alpha(px[0]), 0, "углы прозрачны");
        // Тело шестерёнки между отверстием и зубцами непрозрачно.
        let body = px[(n / 2) * n + n / 2 + (0.25 * n as f32) as usize];
        assert_eq!(alpha(body), 255);
    }

    #[test]
    fn update_icon_draws_with_ink_and_leaves_corners_empty() {
        let n = 64;
        let px = update(n, INK);
        assert_eq!(px.len(), n * n);
        assert_eq!(alpha(px[0]), 0);
        // Стебель стрелки по центру сверху непрозрачен.
        assert_eq!(alpha(px[(0.30 * n as f32) as usize * n + n / 2]), 255);
        assert!(px.iter().any(|p| alpha(*p) == 255));
    }

    #[test]
    fn float_toggle_is_a_raised_panel_with_a_handle_in_ink_colour() {
        let n = 80;
        let px = float_toggle(n, INK);
        assert_eq!(px.len(), n * n);
        assert_eq!(alpha(px[0]), 0, "углы прозрачны");
        for p in &px {
            if alpha(*p) == 255 {
                assert_eq!((*p as u32) & 0x00FF_FFFF, 0x00FF_FFFF, "рисуется только цветом ink");
            }
        }
        // Панель приподнята: у нижнего края экрана под ней пусто, а сверху над ней — ручка.
        let row = |y: usize| (0..n).any(|x| alpha(px[y * n + x]) > 200 && x > n / 3 && x < 2 * n / 3);
        assert!(!row((0.80 * n as f32) as usize), "под плавающей панелью пусто");
        assert!((28..34).any(|y| alpha(px[y * n + n / 2]) > 200), "над панелью ручка");
        assert!(float_toggle(0, INK).is_empty());
    }

    #[test]
    fn outline_icons_use_only_the_ink_colour_and_leave_corners_empty() {
        let n = 64;
        for px in [clipboard(n, INK), phrases(n, INK), brush(n, INK), book(n, INK)] {
            assert_eq!(px.len(), n * n);
            assert_eq!(alpha(px[0]), 0);
            assert_eq!(alpha(px[n * n - 1]), 0);
            assert!(px.iter().any(|p| alpha(*p) == 255));
            for p in &px {
                if alpha(*p) == 255 {
                    assert_eq!((*p as u32) & 0x00FF_FFFF, 0x00FF_FFFF);
                }
            }
        }
        assert_ne!(clipboard(n, INK), phrases(n, INK));
        assert_ne!(brush(n, INK), book(n, INK));
        assert!(clipboard(0, INK).is_empty() && phrases(0, INK).is_empty());
        assert!(brush(0, INK).is_empty() && book(0, INK).is_empty());
    }

    #[test]
    fn brush_has_solid_bristles_hollow_handle_and_ferrule_and_book_has_a_spine() {
        let n = 64;
        let at = |px: &Vec<i32>, fx: f32, fy: f32| alpha(px[(fy * n as f32) as usize * n + (fx * n as f32) as usize]);
        let br = brush(n, INK);
        assert_eq!(at(&br, 0.32, 0.68), 255, "щетина закрашена");
        assert_eq!(at(&br, 0.64, 0.36), 0, "ручка пуста внутри");
        assert_eq!(at(&br, 0.68, 0.40), 255, "край ручки");
        assert_eq!(at(&br, 0.45, 0.55), 0, "обойма пуста внутри");
        assert_eq!(at(&br, 0.51, 0.61), 255, "край обоймы");
        assert_eq!(at(&br, 0.40, 0.83), 0, "рядом с щетиной пусто");
        let bk = book(n, INK);
        assert_eq!(at(&bk, 0.50, 0.55), 255, "корешок");
        assert_eq!(at(&bk, 0.44, 0.48), 0, "между корешком и строками пусто");
    }

    #[test]
    fn smile_icon_has_colon_dots_and_a_bracket_and_stays_inside() {
        let n = 64;
        let px = smile(n, INK);
        assert_eq!(px.len(), n * n);
        assert_eq!(alpha(px[0]), 0);
        let at = |fx: f32, fy: f32| alpha(px[(fy * n as f32) as usize * n + (fx * n as f32) as usize]);
        assert_eq!(at(0.24, 0.40), 255, "верхняя точка двоеточия");
        assert_eq!(at(0.24, 0.62), 255, "нижняя точка двоеточия");
        assert_eq!(at(0.80, 0.51), 255, "середина скобки");
        assert_eq!(at(0.70, 0.27), 255, "верхний конец скобки высоко");
        assert_eq!(at(0.70, 0.75), 255, "нижний конец скобки низко");
        assert_eq!(at(0.24, 0.51), 0, "между точками пусто");
        assert!(smile(0, INK).is_empty());
    }

    #[test]
    fn strike_bar_is_solid_in_the_middle_with_round_ends() {
        let px = strike(20, 3, INK);
        assert_eq!(px.len(), 60);
        assert_eq!(alpha(px[3 / 2 * 20 + 10]), 255);
        assert!(alpha(px[0]) < 255);
        assert!(strike(0, 3, INK).is_empty());
    }
}
