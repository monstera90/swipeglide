// Версия: 4.4 (18.12)
//! Состояние и логика клавиатуры без зависимостей от Android:
//! геометрия клавиш, мультитач, Shift (однократный / Caps), переключение
//! буквы/символы, язык (свайп по пробелу), долгое нажатие («ё», «ъ»),
//! повтор Backspace, действие клавиши Enter.
//!
//! Ввод — это вызовы `touch` / `tick`, вывод — список [`Effect`] (что отправить
//! в поле ввода) и [`Frame`] (что нарисовать). Android-слой в `android.rs`
//! только исполняет эффекты и рисует кадр.
//!
//! Glide-ввод (свайп): палец, начавший на букве и вышедший за её клавишу, больше не
//! вводит эту букву. Пока он движется, копится траектория (`GlidePoint`: x, y, время),
//! а при отпускании её разбирает `decoder` по словарю текущего языка, и в поле уходит
//! лучшее слово. Пробел после него не ставится сразу: он появляется перед следующим словом
//! (свайпом или по буквам), а знак препинания встаёт вплотную к слову (пробел можно отключить
//! настройкой). Нет словаря или подходящего слова — не вводится ничего.
//! Свайп по пробелу (смена языка) и долгое нажатие («ё», «ъ») работают как раньше.
//! Перед свайп-словом пробел ставится и после набранного по буквам (`Effect::CommitGlide`).
//! Backspace сразу после свайпа удаляет всё введённое слово (`Effect::DeleteWord`);
//! следующие нажатия и удержание удаляют по одному символу.
//!
//! Меню настроек: на раскладке знаков слева в третьем ряду стоит кнопка «⚙». Она открывает
//! дополнительное меню (`menu`). Кнопки меню стоят в двух нижних рядах (где достаёт большой палец)
//! сеткой из пяти колонок правее «←». Нижний ряд — повседневные инструменты: «AI», буфер обмена,
//! шаблоны, слова. Ряд над ним — настройка: кисточка, кнопка плавающего режима (включает и выключает
//! `floating`; выбор уходит наружу эффектом `Effect::FloatingChanged`), «↕», «⚙» (экран настроек
//! приложения, `Effect::OpenSettings`) и загрузка (проверка обновлений). Кисточка открывает
//! палитру выбора цвета прямо на клавиатуре (`palette`, `picker`): бегунок яркости и круг занимают
//! три верхних ряда, цвет меняется под пальцем сразу, а при отпускании уходит наружу эффектом
//! `Effect::ColorChanged`. Слева от палитры стоят две кнопки одного размера: «↺» (без подписи)
//! возвращает стандартный цвет, под ней «←» закрывает палитру, а из меню возвращает на раскладку
//! знаков. Палитра занимает всю высоту клавиатуры, включая нижний ряд.
//! У кнопок меню нет подписей: смысл видно по значку. Шестерёнку (и ту, что открывает меню на
//! раскладке знаков, и «Настройки клавиатуры») и значок плавающего режима рисует `icons` в
//! пикселях (`Frame::icons`). Кнопка плавающего режима — переключатель: выбрана (подсвечена, панель
//! на значке приподнята) — клавиатура плавающая, не выбрана — прикреплена. Смена режима не закрывает
//! меню: даже если приложение после неё заново запустит ввод, `restart` оставляет меню открытым.
//! Кнопка со значком загрузки проверяет обновления приложения (`Effect::CheckUpdate`); на экране
//! настроек такой кнопки больше нет.
//!
//! Буфер обмена: в нижнем ряду меню правее кнопки «AI» стоит кнопка «📋». Она открывает панель
//! буфера (`clip`) на месте кнопок меню: записи (до `CLIP_MAX`, самая новая первой) лежат карточками в
//! две колонки по пять, номер записи — в `KeyKind::ClipItem`. Сами записи (текст и картинки) хранит
//! Kotlin, он же рисует их содержимое поверх карточек; Rust знает только их число (`set_clip_count`)
//! и места карточек (`clip_card`). Касание карточки — `Effect::ClipPaste`, долгое нажатие —
//! `Effect::ClipDelete`, кнопка «🗑» слева над «←» — `Effect::ClipClear`. «←» закрывает панель.
//! В приложении содержимое панелей показывает меню над клавиатурой (Kotlin, `PanelOverlay`): сразу после
//! открытия панели Kotlin вызывает `close_panels`, и клавиатура остаётся буквами.
//!
//! Крайняя справа кнопка ряда ИИ-кнопок (над «х» верхнего ряда букв) переключает стиль нейросети.
//! Кнопки «≡» и переключения моделей стоят в ряду заглушек на раскладке знаков: «≡» — крайняя
//! справа, переключение — левее неё. Модели переключаются по кругу (`Effect::ModelNext`; сам круг
//! считает Kotlin, а подпись «2/3» — номер модели и их число — приходит через `set_model`).
//! «≡» открывает выпадающее меню (`drop_open`) — ряд над рядом заглушек, как у «Aa», но ровно по
//! числу кнопок (`drop_items`): все кнопки меню настроек (кисточка, режим, размер, настройки,
//! обновление, слова). Меню закрывается после любой кнопки. В плавающем режиме ряд тоже стоит над
//! дополнительным рядом: панель на это время становится выше на один ряд (`strip_space`).
//! Палитра из меню открывается поверх клавиатуры, а «←» возвращает на клавиатуру.
//!
//! Дополнительный ряд (ряд ИИ-кнопок) несёт и кнопки буфера обмена и частых фраз (шаблонов): они
//! стоят в нём сразу после «:)» и нарисованы простыми контурными значками (`icons`). Нажатие
//! открывает ту же панель, что и из меню, но «←» из неё возвращает прямо на клавиатуру
//! (`panel_from_row`). Если ряд выключен, кнопки остаются в нижнем ряду меню, как раньше. На раскладке
//! цифр и знаков вместо ряда ИИ-кнопок стоит ряд из десяти кнопок: восемь заглушек, переключение
//! модели и «≡» (`symbols_extra_row`).
//!
//! Шаблоны: в нижнем ряду меню правее кнопки буфера стоит кнопка «📝». Она открывает панель
//! шаблонов (`tmpl`) — такую же по виду, как буфер обмена: карточки в две колонки по пять рядов
//! (`KeyKind::TemplateItem`, по порядку слева направо и вниз). Шаблонов до `TEMPLATE_MAX` (30): когда
//! они не помещаются, панель прокручивается рядами — палец тянет её вверх или вниз (`tmpl_row` — первый
//! видимый ряд, `tmpl_drag` — палец, который тянет), а Kotlin рисует полосу прокрутки
//! (`tmpl_scroll_info`). Число шаблонов Rust узнаёт от Kotlin (`set_tmpl_count`), тексты хранит
//! и рисует Kotlin. Касание карточки — `Effect::TemplatePaste`, долгое нажатие — `Effect::TemplateEdit`
//! (редактор с кнопками «Сохранить» и «Удалить»), кнопка «＋» слева над «←» — `Effect::TemplateAdd`
//! (редактор нового шаблона). «←» закрывает панель.
//!
//! Слова пользователя: в нижнем ряду меню правее кнопки шаблонов стоит кнопка «📖». Она открывает\n//! отдельный экран приложения (`Effect::OpenWords`) со списком слов, добавленных в личный словарь:\n//! там слова удаляют по одному или очищают список целиком. Меню при этом остаётся открытым.\n//!\n//! Плавающий режим: клавиатура — узкая панель (`panel_rect`) с ручкой сверху, которую можно
//! перетащить в любое место окна клавиатуры. Окно клавиатуры в этом режиме выше самой панели
//! (`height_px`), вне панели оно прозрачно и пропускает касания к приложению: Kotlin берёт границы
//! панели через `panel_bound` и отдаёт их системе областью касаний. Положение хранится долями
//! свободного места (`float_fx`, `float_fy`: 0…1000 — слева направо, сверху вниз) и после
//! перетаскивания уходит наружу эффектом `Effect::FloatMoved`.
//!
//! Высота клавиатуры: в меню (не в плавающем режиме) есть кнопка «↕». Она закрывает меню
//! и включает режим изменения размера (`resizing`): над клавиатурой появляется «хвостик» (`tail_rect`,
//! `Frame::tail`) — вкладка с ручкой, за которую клавиатуру тянут вверх (выше) или вниз (ниже). Высота
//! рядов умножается на `scale` (`SCALE_MIN`…`SCALE_MAX`, а вверх ещё и не больше половины экрана);
//! палец считается в координатах экрана (`set_screen_offset`), потому что окно клавиатуры при этом
//! растёт и координаты внутри него съезжают. Отпустили палец — `Effect::ScaleChanged` (тысячные доли)
//! сохраняется в настройках. Короткое касание хвостика (без перетаскивания) убирает его; сброс при
//! новом поле ввода тоже. Размер действует и на плавающую панель.

use crate::color;
use crate::decoder;
use crate::dictionary::{self, Dictionary};
use crate::icons;
use crate::layout::{self, Key, KeyKind, Lang};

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
/// EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING: поле просит ничего не запоминать.
const IME_FLAG_NO_PERSONALIZED_LEARNING: i32 = 0x0100_0000;

pub const REPEAT_DELAY_MS: i64 = 400;
pub const REPEAT_INTERVAL_MS: i64 = 50;
/// Через сколько мс удержания клавиша с `alt` вводит дополнительный символ.
pub const LONG_PRESS_MS: i64 = 350;
/// Горизонтальный свайп по пробелу (dp), после которого меняется язык.
pub const LANG_SWIPE_DP: f32 = 40.0;
/// Плавающая панель: ширина не больше этой (dp) и не больше доли ширины экрана.
pub const FLOAT_MAX_WIDTH_DP: f32 = 480.0;
pub const FLOAT_WIDTH_FRACTION: f32 = 0.9;
/// Ширина кнопок «←» и «↺» в меню — десятые доли ширины клавиатуры (как у «ABC» / «?123»).
const MENU_BUTTON_UNITS: f32 = 1.5;
/// Колонок в сетке кнопок меню (правее колонки «←»). Кнопки одного ряда стоят в одних и тех же
/// колонках, поэтому положение каждой кнопки не прыгает от режима к режиму.
const MENU_COLUMNS: usize = 5;
/// Кнопка меню не шире этого числа её высот (на планшетах и в ландшафте ячейка бывает очень широкой).
const MENU_TILE_MAX_ASPECT: f32 = 2.0;
/// Сколько последних записей помнит буфер обмена.
pub const CLIP_MAX: usize = 10;
/// Карточек буфера в одной колонке (колонок две: 5 + 5 = `CLIP_MAX`).
const CLIP_PER_COLUMN: usize = 5;
/// Сколько шаблонов можно сохранить (в панели видно 10, остальные — прокруткой по рядам).
pub const TEMPLATE_MAX: usize = 30;
/// Сдвиг пальца по панели шаблонов (dp), с которого это уже прокрутка, а не касание карточки.
const TMPL_SCROLL_SLOP_DP: f32 = 8.0;
/// Высота ручки над рядами клавиш (dp).
pub const FLOAT_HANDLE_DP: f32 = 24.0;
/// Какую долю высоты экрана занимает окно клавиатуры в плавающем режиме (место для перетаскивания).
pub const FLOAT_AREA_FRACTION: f32 = 0.7;
/// Зазор между нижним краем панели и краем окна (dp).
pub const FLOAT_BOTTOM_GAP_DP: f32 = 6.0;
/// Высота клавиатуры: множитель высоты рядов (1.0 — стандартная).
pub const SCALE_MIN: f32 = 0.7;
pub const SCALE_MAX: f32 = 1.6;
/// Увеличивать клавиатуру можно до этой доли высоты экрана (но не меньше стандартной высоты).
pub const SCALE_SCREEN_FRACTION: f32 = 0.5;
/// «Хвостик» изменения размера над клавиатурой: высота и ширина вкладки (dp) и запас касания по бокам.
pub const TAIL_DP: f32 = 28.0;
pub const TAIL_WIDTH_DP: f32 = 120.0;
pub const TAIL_SLOP_DP: f32 = 16.0;
/// Сдвиг пальца по хвостику (dp), с которого это уже перетаскивание, а не касание.
pub const RESIZE_SLOP_DP: f32 = 4.0;
/// Слова короче или длиннее не запоминаются в личный словарь (буквы).
pub const MIN_LEARN_LEN: usize = 3;
pub const MAX_LEARN_LEN: usize = 30;
/// Слово из поля ввода, которое надо запомнить вместо набранного `typed`. `field` — целое слово
/// перед курсором. Приложение может заново запустить ввод посреди слова (часто сразу после первой
/// буквы), и тогда `typed` — только конец слова: запоминаем то, что действительно стоит в поле.
/// `None` — поле не подтверждает набранное или такое слово запоминать нельзя.
pub fn field_word(lang: Lang, typed: &str, field: &str) -> Option<String> {
    let word = field.to_lowercase().replace('ё', "е");
    let letters = match lang {
        Lang::Ru => 'а'..='я',
        Lang::En => 'a'..='z',
    };
    let fits = !typed.is_empty()
        && word.ends_with(typed)
        && word.chars().count() <= MAX_LEARN_LEN
        && word.chars().all(|c| letters.contains(&c));
    fits.then_some(word)
}

/// Сколько точек траектории свайпа хранить (защита от бесконечного жеста).
pub const MAX_GLIDE_POINTS: usize = 2000;

pub const COLOR_BG: u32 = 0xFF20_2124;
pub const COLOR_KEY: u32 = 0xFF3C_4043;
pub const COLOR_KEY_SPECIAL: u32 = 0xFF2D_2F31;
pub const COLOR_KEY_PRESSED: u32 = 0xFF5F_6368;
pub const COLOR_KEY_ACCENT: u32 = 0xFF1E_88E5;
pub const COLOR_TEXT: u32 = 0xFFFF_FFFF;
/// Приглушённый цвет подсказки долгого нажатия в углу клавиши.
pub const COLOR_HINT: u32 = 0x99FF_FFFF;
/// Цвет ручки плавающей панели.
pub const COLOR_HANDLE: u32 = 0x99FF_FFFF;
/// Цвет линии, которую рисует свайп за пальцем (непрозрачный: полупрозрачные звенья
/// в местах наложения давали бы тёмные пятна).
pub const COLOR_TRAIL: u32 = 0xFF8A_B4F8;
/// Толщина линии свайпа (dp).
pub const TRAIL_WIDTH_DP: f32 = 5.0;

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

/// Одна точка траектории свайпа: координаты (px) и время события (мс, uptime).
/// Время декодеру пока не нужно: оно пригодится тренажёру (запись траекторий).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlidePoint {
    pub x: f32,
    pub y: f32,
    pub t: i64,
}

/// Только что введённое свайпом слово: его целиком убирает следующий Backspace.
struct SwipedWord {
    word: String,
    /// Отложенный пробел, стоявший перед этим словом (`space_after` до свайпа).
    after: Option<String>,
}

/// Свайп в процессе: палец `id` начал на букве; `active` — он уже вышел за её клавишу.
struct Glide {
    id: i32,
    active: bool,
    points: Vec<GlidePoint>,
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
    /// Вставить `text`, поставив перед ним пробел, если прямо перед курсором всё ещё стоит
    /// `after` (свайп-слово и знаки за ним). Иначе (поле очищено, курсор переставлен) — без пробела.
    CommitSpaced { after: String, text: String },
    /// Свайп-слово, перед которым отложенного пробела нет (до него печатали по буквам, переставили
    /// курсор и т. п.): пробел ставится, если перед курсором буква, цифра или знак препинания.
    CommitGlide(String),
    /// Backspace сразу после свайпа: удалить слово `word` целиком, а с ним и пробел, поставленный
    /// перед ним после `after` (пусто — пробел не ставился). Если слова перед курсором уже нет,
    /// удаляется один символ.
    DeleteWord { word: String, after: String },
    /// Отправить нажатие системной клавиши (KeyEvent.KEYCODE_*).
    SendKey(i32),
    /// Выполнить действие редактора (Go / Search / Send / Next / Done).
    EditorAction(i32),
    /// Тактильный отклик.
    Haptic,
    /// Язык переключён (код — `Lang::code`): Android сохраняет выбор.
    LangChanged(i32),
    /// Слово набрано по буквам: запомнить его в личном словаре (слово, код языка `Lang::code`).
    LearnWord(String, i32),
    /// Плавающий режим включён или выключен кнопкой в меню настроек: Android сохраняет выбор.
    FloatingChanged(bool),
    /// Панель перетащили: положение в тысячных долях свободного места (x, y), Android сохраняет его.
    FloatMoved(i32, i32),
    /// Кнопка «Настройки клавиатуры» в меню: открыть экран настроек приложения.
    OpenSettings,
    /// Кнопка «Проверить обновления» в меню: Android проверяет, нет ли новой сборки, и показывает итог.
    CheckUpdate,
    /// Кнопка «📖» в меню: открыть экран со списком слов личного словаря.
    OpenWords,
    /// Кнопка «AI» в меню: открыть экран нейросети (модель, стиль, настройки).
    OpenAi,
    /// Цвет выбран на палитре в меню (ARGB, 0 — стандартный): Android сохраняет выбор.
    ColorChanged(u32),
    /// Высоту клавиатуры изменили хвостиком (тысячные доли, 1000 — стандартная): Android сохраняет выбор.
    ScaleChanged(i32),
    /// Карточку буфера обмена нажали: вставить запись №n (0 — самая новая) в поле ввода.
    ClipPaste(usize),
    /// Долгое нажатие на карточку буфера обмена: убрать запись №n.
    ClipDelete(usize),
    /// Кнопка очистки буфера обмена: убрать все записи.
    ClipClear,
    /// Карточку шаблона нажали: вставить шаблон №n (0 — первый) в поле ввода.
    TemplatePaste(usize),
    /// Долгое нажатие на карточку шаблона: открыть редактор шаблона №n.
    TemplateEdit(usize),
    /// Кнопка «＋» в панели шаблонов: открыть редактор нового шаблона.
    TemplateAdd,
    /// Кнопка «✓»: исправить фразу перед курсором или выделение нейросетью.
    AiFix,
    /// Кнопка «→»: дописать текст перед курсором нейросетью.
    AiContinue,
    /// Кнопка «↻»: переписать выделение или весь текст поля в текущем стиле.
    AiRewrite,
    /// Кнопка «✍»: отдать нейросети весь текст поля и дописать задачу.
    AiTask,
    /// Кнопка «:)»: расставить смайлики в выделении или во всём тексте поля.
    AiEmoji,
    /// Стиль переключили кнопкой ряда (код — как в Prefs.aiStyle): Android сохраняет выбор.
    AiStyle(i32),
    /// Кнопка оформления (бит).
    Format(u8),
    /// Крайняя кнопка ряда: Android переключает загруженную модель нейросети на следующую по кругу.
    ModelNext,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub invalidate: bool,
    pub start_tick: bool,
    /// Положение панели изменилось: Android должен пересчитать область касаний окна.
    pub relayout: bool,
}

pub struct DrawKey {
    pub rect: Rect,
    pub color: u32,
    pub label: String,
    /// Мелкий шрифт (подписи длиннее одного символа).
    pub small: bool,
    /// Подсказка долгого нажатия в углу клавиши (пусто — нет).
    pub hint: String,
}

/// Палитра выбора цвета в меню: картинка (пиксели ARGB по строкам) и её левый верхний угол.
pub struct PickerFrame {
    pub left: f32,
    pub top: f32,
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<i32>,
}

pub struct Frame {
    pub width: f32,
    pub height: f32,
    pub bg: u32,
    pub text_color: u32,
    pub corner: f32,
    pub big_text: f32,
    pub small_text: f32,
    pub hint_text: f32,
    pub hint_color: u32,
    pub keys: Vec<DrawKey>,
    /// Линия свайпа за пальцем: точки (px) по порядку; пусто — свайпа нет.
    pub trail: Vec<(f32, f32)>,
    pub trail_color: u32,
    pub trail_width: f32,
    /// Плавающая панель (фон с закруглением); `None` — клавиатура на всю ширину, фон заливает всё окно.
    pub panel: Option<Rect>,
    pub panel_corner: f32,
    /// Ручка перетаскивания (рисуется «таблеткой»); `None` — не плавающий режим.
    pub handle: Option<Rect>,
    pub handle_color: u32,
    /// Палитра выбора цвета (открыта из меню); `None` — не показывается.
    pub picker: Option<PickerFrame>,
    /// Значки кнопок (шестерёнки, плавающий режим): рисуются поверх клавиш, как картинка палитры.
    pub icons: Vec<PickerFrame>,
    /// Где начинается фон клавиатуры без плавающего режима (над ним — прозрачная полоса под хвостик).
    pub body_top: f32,
    /// «Хвостик» изменения размера (вкладка над клавиатурой, того же цвета, что фон; нижний край
    /// заходит под фон); `None` — не показывается.
    pub tail: Option<Rect>,
}

/// Перетаскивание панели: палец `id` держит ручку, `dx`/`dy` — смещение пальца от левого верхнего угла.
struct Drag {
    id: i32,
    dx: f32,
    dy: f32,
}

/// Изменение высоты хвостиком: палец `id` держит вкладку. `start_y` — положение пальца на экране
/// при касании, `start_scale` — высота тогда же, `moved` — палец уже сдвинулся (это не касание).
struct ResizeDrag {
    id: i32,
    start_y: f32,
    start_scale: f32,
    moved: bool,
}

struct KeyRect {
    key: Key,
    rect: Rect,
    hit: Rect,
}

pub struct Keyboard {
    format_open: bool,
    /// Нажата не кнопка оформления: ряд закроется, когда все пальцы поднимутся.
    format_close: bool,
    format: u8,
    /// Открыто выпадающее меню на кнопке «≡» (ряд кнопок над дополнительным рядом, как у «Aa»).
    drop_open: bool,
    /// Нажата не кнопка выпадающего меню: оно закроется, когда все пальцы поднимутся.
    drop_close: bool,
    /// Подпись крайней кнопки ряда («2/3»: номер выбранной модели и сколько их); пусто — «Модель».
    model_label: String,
    density: f32,
    sp: f32,
    width: f32,
    height: f32,
    bottom_inset: f32,
    symbols: bool,
    /// Открыто дополнительное меню настроек (поверх раскладки знаков).
    menu: bool,
    /// Плавающий режим включён.
    floating: bool,
    /// В меню открыта палитра выбора цвета (вместо кнопок меню).
    palette: bool,
    /// В меню открыт буфер обмена (вместо кнопок меню).
    clip: bool,
    /// Сколько записей сейчас в буфере обмена (0…`CLIP_MAX`); сами записи хранит Kotlin.
    clip_count: usize,
    /// В меню открыта панель шаблонов (вместо кнопок меню).
    tmpl: bool,
    /// Буфер или шаблоны открыты кнопкой из ряда ИИ-кнопок, а не из меню: «←» закрывает панель
    /// целиком и возвращает на клавиатуру.
    panel_from_row: bool,
    /// Сколько шаблонов сейчас сохранено (0…`TEMPLATE_MAX`); сами тексты хранит Kotlin.
    tmpl_count: usize,
    /// Первый видимый ряд карточек панели шаблонов (в ряду две карточки).
    tmpl_row: usize,
    /// Палец, который тянет панель шаблонов: (id пальца, y в начале, `tmpl_row` в начале, уже прокрутка).
    tmpl_drag: Option<(i32, f32, usize, bool)>,
    /// Состояние палитры выбора цвета.
    picker: color::Picker,
    /// Палец, ведущий по палитре: (id пальца, часть палитры — бегунок или круг).
    picker_drag: Option<(i32, i32)>,
    /// Выбранный цвет клавиатуры (ARGB), 0 — стандартный.
    theme: u32,
    /// Положение плавающей панели: доли свободного места по горизонтали и вертикали (0…1).
    float_fx: f32,
    float_fy: f32,
    /// Высота экрана (px): от неё зависит высота окна клавиатуры в плавающем режиме.
    screen_h: f32,
    /// Перетаскивание панели в процессе.
    drag: Option<Drag>,
    /// Высота рядов относительно стандартной (1.0). Действует и в плавающем режиме.
    scale: f32,
    /// Включён режим изменения размера: над клавиатурой стоит хвостик.
    resizing: bool,
    /// Перетаскивание хвостика в процессе.
    resize_drag: Option<ResizeDrag>,
    /// Где окно клавиатуры на экране по вертикали (px): положение пальца на экране = y + это значение.
    screen_dy: f32,
    lang: Lang,
    shift: Shift,
    ime_options: i32,
    letters: Vec<Vec<Key>>,
    symbol_rows: Vec<Vec<Key>>,
    /// Показывать дополнительный ряд кнопок над клавиатурой (настройка).
    extra_row: bool,
    /// Стиль нейросети (Prefs.aiStyle): 0 — как у автора, 1 — разговорный, 2 — официальный,
    /// 3 — литературный. Нужен для подписи кнопки стиля.
    ai_style: i32,
    rects: Vec<KeyRect>,
    /// (id пальца, индекс в `rects`)
    pressed: Vec<(i32, usize)>,
    repeat_pointer: Option<i32>,
    repeat_due: i64,
    /// (id пальца, индекс клавиши, время срабатывания): долгое нажатие ждёт своего часа.
    long_press: Option<(i32, usize, i64)>,
    /// (id пальца, x в момент касания): палец лежит на пробеле, возможен свайп языка.
    space_anchor: Option<(i32, f32)>,
    /// Траектория пальца, начавшего на букве (одна за раз).
    glide: Option<Glide>,
    /// Ставить пробел после слова, введённого свайпом (настройка «Ставить пробел автоматически»).
    auto_space: bool,
    /// Отложенный пробел: свайп-слово (и знаки препинания после него), за которым пробел
    /// ещё не поставлен. `None` — пробел перед следующим вводом не нужен.
    space_after: Option<String>,
    /// Последнее свайп-слово, пока после него ничего не вводили и не стирали.
    swiped: Option<SwipedWord>,
    /// Слово, которое сейчас набирают по буквам (нижний регистр): после пробела,
    /// Enter или знака препинания оно уходит в личный словарь.
    typed: String,
    /// Запоминать набранные слова (настройка и тип поля; пароли и e-mail — нет).
    learning: bool,
    /// Словарь для тестов: подменяет общее хранилище, чтобы тесты не мешали друг другу.
    #[cfg(test)]
    test_dict: Option<Dictionary>,
    /// Личный словарь для тестов (вместо общего хранилища).
    #[cfg(test)]
    test_user: Option<Dictionary>,
}

impl Keyboard {
    /// `density` — dp→px, `sp` — sp→px (с учётом масштаба шрифта).
    /// Включённое оформление (биты): им подсвечиваются кнопки. Само оформление ведёт Kotlin.
    pub fn set_format(&mut self, mask: u8) {
        self.format = mask;
    }

    /// Ряд над дополнительным рядом (оформление или выпадающее меню) вообще может быть показан.
    fn strip_allowed(&self) -> bool {
        self.extra_row && !self.menu && !self.resizing
    }

    /// «Aa» есть только в ряду ИИ-кнопок на буквах; «≡» — только в ряду на раскладке знаков.
    fn format_shown(&self) -> bool {
        self.format_open && self.strip_allowed() && !self.symbols
    }

    fn drop_shown(&self) -> bool {
        self.drop_open && self.strip_allowed()
    }

    /// Кнопки выпадающего меню: все кнопки меню настроек (кисточка, режим, «↕», «⚙», обновление, «📖»).
    /// «↕» в плавающем режиме нет, как и в самом меню.
    fn drop_items(&self) -> Vec<(&'static str, KeyKind)> {
        let mut items = vec![("", KeyKind::ColorOpen), ("", KeyKind::FloatToggle)];
        if !self.floating {
            items.push(("↕", KeyKind::ResizeOpen));
        }
        items.push(("⚙", KeyKind::SettingsOpen));
        items.push(("", KeyKind::UpdateOpen));
        items.push(("", KeyKind::WordsOpen));
        items
    }

    /// Ряд из `count` клавиш шириной с клавишу ряда над кнопкой `anchor` дополнительного ряда:
    /// стоит над кнопкой и не выходит за края клавиатуры. В плавающем режиме панель на это время
    /// выше на один ряд (`strip_space`): ряд встаёт между ручкой и дополнительным рядом.
    fn strip_box(&self, anchor: KeyKind, count: usize) -> Option<Rect> {
        if self.width <= 0.0 || count == 0 {
            return None;
        }
        let row = if self.symbols {
            layout::symbols_extra_row()
        } else {
            layout::extra_row()
        };
        let (ox, oy, kw) = self.board();
        let unit = kw / row.iter().map(|k| k.weight).sum::<f32>();
        let at = row.iter().position(|k| k.kind == anchor)?;
        let before: f32 = row[..at].iter().map(|k| k.weight).sum();
        let center = ox + unit * (before + row[at].weight / 2.0);
        let span = (unit * count as f32).min(kw);
        let left = (center - span / 2.0).clamp(ox, ox + kw - span);
        let top = if self.floating {
            oy - self.strip_space() + self.v_pad()
        } else {
            0.0
        };
        Some(Rect {
            left,
            top,
            right: left + span,
            bottom: top + self.row_height(),
        })
    }

    /// Ряд оформления: четыре клавиши над кнопкой «Aa» шириной с неё.
    fn format_box(&self) -> Option<Rect> {
        if !self.format_shown() {
            return None;
        }
        self.strip_box(KeyKind::FormatOpen, 4)
    }

    /// Выпадающее меню: ряд кнопок над кнопкой «≡», ровно столько, сколько нужно.
    fn drop_box(&self) -> Option<Rect> {
        if !self.drop_shown() {
            return None;
        }
        self.strip_box(KeyKind::MenuDrop, self.drop_items().len())
    }

    /// Открытый ряд над дополнительным рядом: оформление или выпадающее меню.
    fn strip_rect(&self) -> Option<Rect> {
        self.format_box().or_else(|| self.drop_box())
    }

    /// Номер выбранной модели и сколько моделей загружено (оба из Kotlin): подпись крайней кнопки.
    pub fn set_model(&mut self, index: usize, count: usize) {
        self.model_label = if count == 0 {
            String::new()
        } else {
            format!("{}/{}", index.min(count - 1) + 1, count)
        };
    }

    pub fn new(density: f32, sp: f32) -> Keyboard {
        Keyboard {
            format_open: false,
            format_close: false,
            format: 0,
            drop_open: false,
            drop_close: false,
            model_label: String::new(),
            density,
            sp,
            width: 0.0,
            height: 0.0,
            bottom_inset: 0.0,
            symbols: false,
            menu: false,
            floating: false,
            palette: false,
            clip: false,
            clip_count: 0,
            tmpl: false,
            panel_from_row: false,
            tmpl_count: 0,
            tmpl_row: 0,
            tmpl_drag: None,
            picker: color::Picker::new(),
            picker_drag: None,
            theme: 0,
            float_fx: 0.5,
            float_fy: 1.0,
            screen_h: 0.0,
            drag: None,
            scale: 1.0,
            resizing: false,
            resize_drag: None,
            screen_dy: 0.0,
            lang: Lang::Ru,
            shift: Shift::Off,
            ime_options: IME_FLAG_NO_ENTER_ACTION,
            letters: layout::letters(Lang::Ru),
            symbol_rows: layout::symbols(),
            extra_row: false,
            ai_style: 0,
            rects: Vec::new(),
            pressed: Vec::new(),
            repeat_pointer: None,
            repeat_due: 0,
            long_press: None,
            space_anchor: None,
            glide: None,
            auto_space: true,
            space_after: None,
            swiped: None,
            typed: String::new(),
            learning: true,
            #[cfg(test)]
            test_dict: None,
            #[cfg(test)]
            test_user: None,
        }
    }

    /// Цвет клавиатуры из настроек (ARGB, 0 — стандартный).
    pub fn set_color(&mut self, color: u32) {
        // Свой же выбор с палитры возвращается сюда после сохранения: палитру не трогаем,
        // иначе бегунок и круг перескочат из-за пересчёта цвета обратно в HSV.
        if color != self.theme {
            self.theme = color;
            self.picker.set(color);
        }
    }

    /// Показать или убрать дополнительный ряд. `true` — высота клавиатуры изменилась.
    pub fn set_extra_row(&mut self, on: bool) -> bool {
        if self.extra_row == on {
            return false;
        }
        self.extra_row = on;
        self.drop_open = false;
        self.drop_close = false;
        self.rebuild_rects();
        true
    }

    /// Стиль нейросети выбран в настройках (или прочитан при запуске).
    pub fn set_ai_style(&mut self, style: i32) {
        self.ai_style = style;
    }

    /// Сколько рядов у клавиатуры вместе с дополнительным.
    fn row_count(&self) -> usize {
        self.letters.len() + usize::from(self.extra_row)
    }

    /// Включить или выключить автоматический пробел после слова, введённого свайпом.
    pub fn set_auto_space(&mut self, on: bool) {
        self.auto_space = on;
        if !on {
            self.space_after = None;
        }
    }

    /// Включить или выключить запоминание набранных слов в личный словарь.
    pub fn set_learning(&mut self, on: bool) {
        self.learning = on;
        if !on {
            self.typed.clear();
        }
    }

    /// Плавающий режим включён (при старте — из сохранённых настроек, дальше — кнопкой в меню).
    /// `true`, если режим изменился (раскладка перестроена, высота окна другая).
    pub fn set_floating(&mut self, on: bool) -> bool {
        if self.floating == on {
            return false;
        }
        self.floating = on;
        self.drag = None;
        // В плавающем режиме хвостика нет.
        self.resizing = false;
        self.resize_drag = None;
        self.rebuild_rects();
        true
    }

    /// Положение панели из сохранённых настроек (тысячные доли, 0…1000). `true` — положение изменилось.
    pub fn set_float_pos(&mut self, x: i32, y: i32) -> bool {
        let fx = (x.clamp(0, 1000) as f32) / 1000.0;
        let fy = (y.clamp(0, 1000) as f32) / 1000.0;
        if (fx - self.float_fx).abs() < 1e-6 && (fy - self.float_fy).abs() < 1e-6 {
            return false;
        }
        self.float_fx = fx;
        self.float_fy = fy;
        self.rebuild_rects();
        true
    }

    /// Высота экрана в px (нужна, чтобы окно клавиатуры в плавающем режиме было достаточно высоким).
    /// `true` — значение изменилось и высоту view надо пересчитать.
    pub fn set_screen_height(&mut self, px: i32) -> bool {
        let v = px.max(0) as f32;
        if (v - self.screen_h).abs() < f32::EPSILON {
            return false;
        }
        self.screen_h = v;
        // От высоты экрана зависит и предел роста клавиатуры.
        let scaled = (self.scale - 1.0).abs() > 1e-4;
        if scaled {
            self.rebuild_rects();
        }
        self.floating || scaled
    }

    /// Сохранённая высота клавиатуры (тысячные доли, 1000 — стандартная). `true` — высота изменилась.
    pub fn set_scale(&mut self, permille: i32) -> bool {
        let v = (permille as f32 / 1000.0).clamp(SCALE_MIN, SCALE_MAX);
        if (v - self.scale).abs() < 1e-4 {
            return false;
        }
        self.scale = v;
        self.rebuild_rects();
        true
    }

    /// Текущая высота клавиатуры в тысячных долях (с учётом предела по высоте экрана).
    pub fn scale_permille(&self) -> i32 {
        (self.scale_eff() * 1000.0).round() as i32
    }

    /// Где окно клавиатуры на экране по вертикали (`rawY − y` последнего касания), px.
    pub fn set_screen_offset(&mut self, dy: f32) {
        self.screen_dy = dy;
    }

    /// Включён ли режим изменения размера (хвостик над клавиатурой).
    pub fn resizing(&self) -> bool {
        self.resizing
    }

    /// Наибольшая высота: не больше `SCALE_MAX` и половины экрана, но стандартную высоту это не уменьшает.
    fn scale_max(&self) -> f32 {
        if self.screen_h <= 0.0 {
            return SCALE_MAX;
        }
        let rows = self.row_count().max(1) as f32;
        let fit = (self.screen_h * SCALE_SCREEN_FRACTION - self.v_pad() * 2.0)
            / (self.base_row_height() * rows);
        fit.min(SCALE_MAX).max(1.0)
    }

    /// Высота рядов, которая действует сейчас.
    fn scale_eff(&self) -> f32 {
        self.scale.clamp(SCALE_MIN, self.scale_max())
    }

    /// Место над клавиатурой под хвостик (px); 0 — хвостика нет.
    fn tail_space(&self) -> f32 {
        if self.resizing && !self.floating {
            TAIL_DP * self.density
        } else if (self.format_shown() || self.drop_shown()) && !self.floating {
            self.row_height()
        } else {
            0.0
        }
    }

    /// Место под открытый ряд кнопок над дополнительным рядом в плавающем режиме (px): панель
    /// выше на один ряд. Без плавающего режима ряд занимает `tail_space`; 0 — ряда нет.
    fn strip_space(&self) -> f32 {
        if self.floating && (self.format_shown() || self.drop_shown()) {
            self.row_height()
        } else {
            0.0
        }
    }

    /// Вкладка хвостика (видимая часть) в координатах view.
    fn tail_rect(&self) -> Option<Rect> {
        if !self.resizing {
            return if self.floating { None } else { self.strip_rect() };
        }
        if self.tail_space() <= 0.0 || self.width <= 0.0 {
            return None;
        }
        let w = (TAIL_WIDTH_DP * self.density).min(self.width);
        let left = (self.width - w) / 2.0;
        Some(Rect {
            left,
            top: 0.0,
            right: left + w,
            bottom: self.tail_space(),
        })
    }

    /// Область касания хвостика: вкладка и запас по бокам.
    fn tail_hit(&self) -> Option<Rect> {
        let t = self.tail_rect()?;
        let slop = TAIL_SLOP_DP * self.density;
        Some(Rect {
            left: (t.left - slop).max(0.0),
            top: t.top,
            right: (t.right + slop).min(self.width),
            bottom: t.bottom,
        })
    }

    /// Граница области касания хвостика для Kotlin (0 — left, 1 — top, 2 — right, 3 — bottom), px;
    /// −1 — хвостика нет.
    pub fn tail_bound(&self, side: i32) -> i32 {
        match self.tail_hit() {
            Some(r) => match side {
                0 => r.left.floor() as i32,
                1 => r.top.floor() as i32,
                2 => r.right.ceil() as i32,
                _ => r.bottom.ceil() as i32,
            },
            None => -1,
        }
    }

    fn float_handle_h(&self) -> f32 {
        FLOAT_HANDLE_DP * self.density
    }

    fn float_bottom_reserve(&self) -> f32 {
        self.bottom_inset + FLOAT_BOTTOM_GAP_DP * self.density
    }

    /// Ширина плавающей панели.
    fn float_width(&self) -> f32 {
        let wide = (self.width * FLOAT_WIDTH_FRACTION).min(FLOAT_MAX_WIDTH_DP * self.density);
        wide.min(self.width).max(0.0)
    }

    /// Высота плавающей панели: ручка, ряды и отступы.
    fn float_total_h(&self) -> f32 {
        self.float_handle_h()
            + self.strip_space()
            + self.row_height() * self.row_count() as f32
            + self.v_pad() * 2.0
    }

    /// Плавающая панель целиком (с ручкой) в координатах view; `None`, если режим выключен
    /// или у клавиатуры ещё нет размеров.
    pub fn panel_rect(&self) -> Option<Rect> {
        if !self.floating || self.width <= 0.0 || self.height <= 0.0 {
            return None;
        }
        let w = self.float_width();
        let h = self.float_total_h();
        let max_left = (self.width - w).max(0.0);
        let max_top = (self.height - h - self.float_bottom_reserve()).max(0.0);
        let left = self.float_fx.clamp(0.0, 1.0) * max_left;
        let top = self.float_fy.clamp(0.0, 1.0) * max_top;
        Some(Rect {
            left,
            top,
            right: left + w,
            bottom: top + h,
        })
    }

    /// Область ручки перетаскивания (верхняя полоса панели).
    fn handle_rect(&self) -> Option<Rect> {
        let p = self.panel_rect()?;
        Some(Rect {
            left: p.left,
            top: p.top,
            right: p.right,
            bottom: p.top + self.float_handle_h(),
        })
    }

    /// Граница панели для Kotlin (0 — left, 1 — top, 2 — right, 3 — bottom), px; −1 — не плавающий режим.
    pub fn panel_bound(&self, side: i32) -> i32 {
        match self.panel_rect() {
            Some(r) => match side {
                0 => r.left.floor() as i32,
                1 => r.top.floor() as i32,
                2 => r.right.ceil() as i32,
                _ => r.bottom.ceil() as i32,
            },
            None => -1,
        }
    }

    /// Левый верхний угол, ширина клавиш: (x, y, ширина). Без плавающего режима — весь view.
    fn board(&self) -> (f32, f32, f32) {
        match self.panel_rect() {
            Some(p) => (
                p.left,
                p.top + self.float_handle_h() + self.strip_space(),
                p.right - p.left,
            ),
            None => (0.0, self.tail_space(), self.width),
        }
    }

    /// Панель перетащили: новый левый верхний угол (px) переводится в доли свободного места.
    fn drag_to(&mut self, left: f32, top: f32) {
        let w = self.float_width();
        let h = self.float_total_h();
        let max_left = (self.width - w).max(0.0);
        let max_top = (self.height - h - self.float_bottom_reserve()).max(0.0);
        self.float_fx = if max_left > 0.0 {
            (left / max_left).clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.float_fy = if max_top > 0.0 {
            (top / max_top).clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.rebuild_rects();
    }

    fn float_pos_permille(&self) -> (i32, i32) {
        (
            (self.float_fx * 1000.0).round() as i32,
            (self.float_fy * 1000.0).round() as i32,
        )
    }

    pub fn floating(&self) -> bool {
        self.floating
    }

    /// Открыто ли меню настроек.
    pub fn menu_open(&self) -> bool {
        self.menu
    }

    /// Число записей в буфере обмена (их хранит Kotlin). `true` — число изменилось: карточки
    /// пересчитаны, панель надо перерисовать.
    pub fn set_clip_count(&mut self, count: usize) -> bool {
        let count = count.min(CLIP_MAX);
        if count == self.clip_count {
            return false;
        }
        self.clip_count = count;
        if self.menu && self.clip {
            self.rebuild_rects();
        }
        true
    }

    /// Открыта ли панель буфера обмена.
    pub fn clip_open(&self) -> bool {
        self.menu && self.clip
    }

    /// Вся область панели буфера обмена (px); `None` — панель закрыта.
    pub fn clip_panel(&self) -> Option<Rect> {
        if self.clip_open() {
            self.clip_area()
        } else {
            None
        }
    }

    /// Число шаблонов (их хранит Kotlin). `true` — число изменилось: карточки пересчитаны,
    /// панель надо перерисовать.
    pub fn set_tmpl_count(&mut self, count: usize) -> bool {
        let count = count.min(TEMPLATE_MAX);
        if count == self.tmpl_count {
            return false;
        }
        self.tmpl_count = count;
        self.tmpl_row = self.tmpl_row.min(self.tmpl_max_row());
        if self.menu && self.tmpl {
            self.rebuild_rects();
        }
        true
    }

    /// Сколько рядов карточек во всех шаблонах (в ряду две карточки).
    fn tmpl_rows(&self) -> usize {
        (self.tmpl_count.min(TEMPLATE_MAX) + 1) / 2
    }

    /// Самый нижний первый видимый ряд: дальше панель не прокручивается.
    fn tmpl_max_row(&self) -> usize {
        self.tmpl_rows().saturating_sub(CLIP_PER_COLUMN)
    }

    /// Для полосы прокрутки: 0 — первый видимый ряд, 1 — всего рядов, 2 — сколько рядов видно сразу.
    pub fn tmpl_scroll_info(&self, what: i32) -> i32 {
        match what {
            0 => self.tmpl_row as i32,
            1 => self.tmpl_rows() as i32,
            _ => CLIP_PER_COLUMN as i32,
        }
    }

    /// Открыта ли панель шаблонов.
    pub fn tmpl_open(&self) -> bool {
        self.menu && self.tmpl
    }

    /// Закрыть панель буфера обмена или шаблонов и вернуться к буквам (как после нажатия карточки,
    /// но ничего не вставляется). Kotlin вызывает это сразу после открытия панели: содержимое
    /// показывает своё окно над клавиатурой (`PanelOverlay`), а сама клавиатура остаётся буквами.
    /// `true` — панель была открыта.
    pub fn close_panels(&mut self) -> bool {
        if !(self.menu && (self.clip || self.tmpl)) {
            return false;
        }
        self.menu = false;
        self.panel_from_row = false;
        self.clip = false;
        self.tmpl = false;
        self.symbols = false;
        self.tmpl_drag = None;
        self.rebuild_rects();
        true
    }

    /// Вся область панели шаблонов (px); `None` — панель закрыта.
    pub fn tmpl_panel(&self) -> Option<Rect> {
        if self.tmpl_open() {
            self.clip_area()
        } else {
            None
        }
    }

    /// Место карточки шаблона `i` (px); `None` — панель закрыта или такого шаблона нет.
    pub fn tmpl_card(&self, i: usize) -> Option<Rect> {
        if !self.tmpl_open() {
            return None;
        }
        self.rects
            .iter()
            .find(|kr| kr.key.kind == KeyKind::TemplateItem(i))
            .map(|kr| kr.rect)
    }

    /// Цвет подписей клавиатуры (ARGB): Kotlin рисует им текст записей на карточках.
    pub fn text_color(&self) -> u32 {
        color::palette(self.theme).text
    }

    /// Место карточки записи `i` (px); `None` — панель закрыта или такой записи нет.
    pub fn clip_card(&self, i: usize) -> Option<Rect> {
        if !self.clip_open() {
            return None;
        }
        self.rects
            .iter()
            .find(|kr| kr.key.kind == KeyKind::ClipItem(i))
            .map(|kr| kr.rect)
    }

    /// Текущий язык раскладки.
    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// Сменить язык (при старте — из сохранённых настроек, по свайпу — из `touch`).
    /// `true`, если язык изменился и раскладка перестроена.
    pub fn set_lang(&mut self, lang: Lang) -> bool {
        if lang == self.lang {
            return false;
        }
        self.lang = lang;
        self.typed.clear();
        self.letters = layout::letters(lang);
        self.rebuild_rects();
        true
    }

    /// Высота ряда при стандартном размере.
    fn base_row_height(&self) -> f32 {
        52.0 * self.density
    }
    fn row_height(&self) -> f32 {
        self.base_row_height() * self.scale_eff()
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
        if self.floating {
            // Окно выше панели: в нём панель можно перетащить; вне панели оно прозрачно.
            let need = self.float_total_h() + self.float_bottom_reserve() + 16.0 * self.density;
            return need.max(self.screen_h * FLOAT_AREA_FRACTION) as i32;
        }
        (self.row_height() * self.row_count() as f32
            + self.v_pad() * 2.0
            + self.bottom_inset
            + self.tail_space()) as i32
    }

    /// Высота системной навигационной панели. `true`, если значение изменилось.
    pub fn set_inset(&mut self, inset: i32) -> bool {
        let v = inset.max(0) as f32;
        if (v - self.bottom_inset).abs() < f32::EPSILON {
            return false;
        }
        self.bottom_inset = v;
        // Положение плавающей панели зависит от отступа снизу, а позиции клавиш кэшируются:
        // без пересчёта панель уезжает, а клавиши остаются на старом месте.
        if self.floating {
            self.rebuild_rects();
        }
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
        self.long_press = None;
        self.space_anchor = None;
        self.glide = None;
        self.typed.clear();
        self.swiped = None;
        self.drag = None;
        self.picker_drag = None;
        self.resizing = false;
        self.format_open = false;
        self.format_close = false;
        self.format = 0;
        self.drop_open = false;
        self.drop_close = false;
        self.resize_drag = None;
        self.symbols = false;
        self.menu = false;
        self.palette = false;
        self.clip = false;
        self.tmpl = false;
        self.panel_from_row = false;
        self.tmpl_row = 0;
        self.tmpl_drag = None;
        self.shift = Shift::Off;
        self.ime_options = ime_options;
        self.rebuild_rects();
    }

    /// Повторный запуск ввода в том же поле (приложение подстроилось под новую высоту окна после
    /// смены режима и т. п.): как `reset`, но открытое меню настроек, палитра и раскладка под ними
    /// остаются, чтобы пользователю не приходилось открывать меню заново.
    pub fn restart(&mut self, ime_options: i32) {
        let (menu, palette, clip, tmpl, symbols) =
            (self.menu, self.palette, self.clip, self.tmpl, self.symbols);
        let (tmpl_row, from_row) = (self.tmpl_row, self.panel_from_row);
        let (open, mask) = (self.format_open, self.format);
        self.reset(ime_options);
        (self.format_open, self.format) = (open, mask);
        self.rebuild_rects();
        if menu {
            self.menu = true;
            self.palette = palette;
            self.clip = clip;
            self.tmpl = tmpl;
            self.panel_from_row = from_row;
            self.tmpl_row = tmpl_row.min(self.tmpl_max_row());
            self.symbols = symbols;
            self.rebuild_rects();
        }
    }

    fn rebuild_rects(&mut self) {
        self.pressed.clear();
        self.long_press = None;
        self.space_anchor = None;
        self.glide = None;
        let mut out: Vec<KeyRect> = Vec::new();
        if self.menu {
            out = self.menu_rects();
        } else if self.width > 0.0 {
            let (ox, oy, kw) = self.board();
            let rh = self.row_height();
            let gap = self.gap();
            let rows = if self.symbols {
                &self.symbol_rows
            } else {
                &self.letters
            };
            // Дополнительный ряд один: на буквах — ИИ-кнопки, на цифрах и знаках — пустые заглушки.
            let extra = match (self.extra_row, self.symbols) {
                (false, _) => Vec::new(),
                (true, false) => layout::extra_row(),
                (true, true) => layout::symbols_extra_row(),
            };
            let all = std::iter::once(&extra)
                .chain(rows.iter())
                .filter(|row| !row.is_empty());
            for (r, row) in all.enumerate() {
                let total: f32 = row.iter().map(|k| k.weight).sum();
                let unit = kw / total;
                let top = oy + self.v_pad() + r as f32 * rh;
                let mut x = ox;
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
        if let Some(b) = self.format_box() {
            let w = (b.right - b.left) / 4.0;
            let g = self.gap() / 2.0;
            for (i, (label, bit)) in [("Ж", 1u8), ("К", 2), ("Ч\u{332}", 4), ("З", 8)]
                .into_iter()
                .enumerate()
            {
                let left = b.left + w * i as f32;
                let hit = Rect {
                    left,
                    top: b.top,
                    right: left + w,
                    bottom: b.bottom,
                };
                out.push(KeyRect {
                    key: layout::Key::new(label, KeyKind::Format(bit), 1.0),
                    hit,
                    rect: Rect {
                        left: left + g,
                        top: b.top + g,
                        right: left + w - g,
                        bottom: b.bottom - g,
                    },
                });
            }
        }
        if let Some(b) = self.drop_box() {
            let items = self.drop_items();
            let w = (b.right - b.left) / items.len() as f32;
            let g = self.gap() / 2.0;
            for (i, (label, kind)) in items.into_iter().enumerate() {
                let left = b.left + w * i as f32;
                let hit = Rect {
                    left,
                    top: b.top,
                    right: left + w,
                    bottom: b.bottom,
                };
                out.push(KeyRect {
                    key: layout::Key::new(label, kind, 1.0),
                    hit,
                    rect: Rect {
                        left: left + g,
                        top: b.top + g,
                        right: left + w - g,
                        bottom: b.bottom - g,
                    },
                });
            }
        }
        self.rects = out;
    }

    /// Клавиши дополнительного меню: два нижних ряда кнопок сеткой (`menu_tile`) и «←» в нижнем
    /// ряду на месте кнопки «ABC». Когда открыта
    /// палитра, остаются только «↺» (стандартный цвет) и «←» — две кнопки в левой колонке, одна
    /// над другой; всё остальное место отдано палитре.
    fn menu_rects(&self) -> Vec<KeyRect> {
        let mut out = Vec::new();
        if self.width <= 0.0 {
            return out;
        }
        if self.clip {
            // «🗑» стоит в ряду над «←»; всё остальное место — карточки записей.
            let above = self.row_count().saturating_sub(2);
            out.push(self.row_key(above, "🗑", KeyKind::ClipClear, 0.0, MENU_BUTTON_UNITS));
            out.extend(self.clip_cards());
        } else if self.tmpl {
            // «＋» стоит в ряду над «←»; всё остальное место — карточки шаблонов.
            let above = self.row_count().saturating_sub(2);
            out.push(self.row_key(above, "＋", KeyKind::TemplateAdd, 0.0, MENU_BUTTON_UNITS));
            out.extend(self.panel_cards(
                self.tmpl_count.min(TEMPLATE_MAX),
                KeyKind::TemplateItem,
                self.tmpl_row,
                true,
            ));
        } else if self.palette {
            // Пиктограмма без подписи; стоит в ряду над «←».
            let above = self.row_count().saturating_sub(2);
            out.push(self.row_key(above, "↺", KeyKind::ColorReset, 0.0, MENU_BUTTON_UNITS));
        } else {
            // Два ряда у нижнего края, где достаёт большой палец. Нижний ряд — то, чем пользуются
            // каждый день: нейросеть, буфер обмена, шаблоны, слова (когда включён ряд ИИ-кнопок,
            // буфер и шаблоны живут в нём и здесь не нужны). Ряд над ним — настройка: цвет,
            // режим, размер, настройки приложения, обновление. Колонки второго ряда не зависят
            // от режима: в плавающем режиме кнопки «↕» нет, и её колонка остаётся пустой.
            let bottom = self.row_count().saturating_sub(1);
            let above = self.row_count().saturating_sub(2);
            // «AI» живёт в ряду ИИ-кнопок над буквами; в меню она нужна, только пока ряд выключен.
            let mut tools: Vec<(&str, KeyKind)> = Vec::new();
            if !self.extra_row {
                tools.push(("AI", KeyKind::AiOpen));
                tools.push(("📋", KeyKind::ClipOpen));
                tools.push(("📝", KeyKind::TemplateOpen));
            }
            tools.push(("", KeyKind::WordsOpen));
            for (col, (label, kind)) in tools.into_iter().enumerate() {
                out.push(self.menu_tile(bottom, col, label, kind));
            }
            out.push(self.menu_tile(above, 0, "", KeyKind::ColorOpen));
            out.push(self.menu_tile(above, 1, "", KeyKind::FloatToggle));
            // Размер клавиатуры. В плавающем режиме кнопки нет: размер меняют в обычном режиме
            // (он действует и на панель).
            if !self.floating {
                out.push(self.menu_tile(above, 2, "↕", KeyKind::ResizeOpen));
            }
            out.push(self.menu_tile(above, 3, "⚙", KeyKind::SettingsOpen));
            out.push(self.menu_tile(above, 4, "", KeyKind::UpdateOpen));
        }
        // Нижний ряд: «←» той же ширины, что «ABC» / «?123» (вес 1.5 из 10).
        out.push(self.bottom_key("←", KeyKind::MenuBack, 0.0, MENU_BUTTON_UNITS));
        out
    }

    /// Место под карточки буфера обмена: все ряды клавиатуры правее левой колонки кнопок.
    /// `None` — клавиатура ещё без размеров или места нет.
    fn clip_area(&self) -> Option<Rect> {
        if self.width <= 0.0 {
            return None;
        }
        let (ox, oy, kw) = self.board();
        let gap = self.gap();
        let rows_h = self.row_count().max(1) as f32 * self.row_height();
        let left = ox + kw / 10.0 * MENU_BUTTON_UNITS + gap;
        let right = ox + kw - gap;
        if right <= left || rows_h <= 0.0 {
            return None;
        }
        let top = oy + self.v_pad();
        Some(Rect {
            left,
            top,
            right,
            bottom: top + rows_h,
        })
    }

    /// Карточки записей буфера обмена: две колонки по `CLIP_PER_COLUMN`, запись 0 — вверху слева,
    /// дальше вниз по колонке, потом вторая колонка. Занимают все ряды клавиатуры правее левой
    /// колонки кнопок.
    fn clip_cards(&self) -> Vec<KeyRect> {
        self.panel_cards(self.clip_count.min(CLIP_MAX), KeyKind::ClipItem, 0, false)
    }

    /// Карточки панели (буфер обмена или шаблоны): `count` штук, две колонки по `CLIP_PER_COLUMN` рядов;
    /// `kind` по номеру карточки даёт вид клавиши. `row_major` — номера идут по рядам (слева направо,
    /// потом вниз), иначе по колонкам (сверху вниз, потом вторая колонка). Показываются только карточки
    /// рядов `first_row`…`first_row + CLIP_PER_COLUMN`: остальные ждут прокрутки.
    fn panel_cards(
        &self,
        count: usize,
        kind: fn(usize) -> KeyKind,
        first_row: usize,
        row_major: bool,
    ) -> Vec<KeyRect> {
        let mut out = Vec::new();
        let Some(area) = self.clip_area() else {
            return out;
        };
        let gap = self.gap();
        let (left, top) = (area.left, area.top);
        let cell_w = (area.right - area.left) / 2.0;
        let cell_h = (area.bottom - area.top) / CLIP_PER_COLUMN as f32;
        for i in 0..count {
            let (col, row) = if row_major {
                (i % 2, i / 2)
            } else {
                (i / CLIP_PER_COLUMN, i % CLIP_PER_COLUMN)
            };
            if row < first_row || row >= first_row + CLIP_PER_COLUMN {
                continue;
            }
            let row = row - first_row;
            let cell = Rect {
                left: left + col as f32 * cell_w,
                top: top + row as f32 * cell_h,
                right: left + (col + 1) as f32 * cell_w,
                bottom: top + (row + 1) as f32 * cell_h,
            };
            out.push(KeyRect {
                key: Key::new("", kind(i), 1.0),
                hit: cell,
                rect: Rect {
                    left: cell.left + gap / 2.0,
                    top: cell.top + gap / 2.0,
                    right: cell.right - gap / 2.0,
                    bottom: cell.bottom - gap / 2.0,
                },
            });
        }
        out
    }

    /// Кнопка меню в ряду `row`, колонка `col` сетки из `MENU_COLUMNS` колонок правее «←».
    /// Высота — высота ряда без зазора, ширина — ячейка без зазоров по бокам (но не больше
    /// `MENU_TILE_MAX_ASPECT` высот), по центру ячейки. Область касания — вся ячейка.
    fn menu_tile(&self, row: usize, col: usize, label: &str, kind: KeyKind) -> KeyRect {
        let (ox, oy, kw) = self.board();
        let rh = self.row_height();
        let gap = self.gap();
        let x0 = ox + kw / 10.0 * MENU_BUTTON_UNITS;
        let cell_w = (ox + kw - x0) / MENU_COLUMNS as f32;
        let cell_left = x0 + cell_w * col as f32;
        let height = rh - gap;
        let width = (cell_w - gap * 2.0).min(height * MENU_TILE_MAX_ASPECT).max(0.0);
        let left = cell_left + (cell_w - width) / 2.0;
        let row_top = oy + self.v_pad() + row as f32 * rh;
        KeyRect {
            key: Key::new(label, kind, 1.0),
            hit: Rect {
                left: cell_left,
                top: row_top,
                right: cell_left + cell_w,
                bottom: row_top + rh,
            },
            rect: Rect {
                left,
                top: row_top + gap / 2.0,
                right: left + width,
                bottom: row_top + gap / 2.0 + height,
            },
        }
    }

    /// Клавиша в нижнем ряду от `from` до `to` десятых долей ширины клавиатуры.
    fn bottom_key(&self, label: &str, kind: KeyKind, from: f32, to: f32) -> KeyRect {
        self.row_key(self.row_count().saturating_sub(1), label, kind, from, to)
    }

    /// Клавиша в ряду `row` от `from` до `to` десятых долей ширины клавиатуры.
    fn row_key(&self, row: usize, label: &str, kind: KeyKind, from: f32, to: f32) -> KeyRect {
        let (ox, oy, kw) = self.board();
        let rh = self.row_height();
        let gap = self.gap();
        let unit = kw / 10.0;
        let row_top = oy + self.v_pad() + row as f32 * rh;
        KeyRect {
            key: Key::new(label, kind, to - from),
            hit: Rect {
                left: ox + unit * from,
                top: row_top,
                right: ox + unit * to,
                bottom: row_top + rh,
            },
            rect: Rect {
                left: ox + unit * from + gap / 2.0,
                top: row_top + gap / 2.0,
                right: ox + unit * to - gap / 2.0,
                bottom: row_top + rh - gap / 2.0,
            },
        }
    }

    /// Место палитры выбора цвета: (левый край, верх, высота) в px. Палитра занимает все ряды
    /// клавиатуры (и нижний тоже) и стоит по центру правее левой колонки кнопок; если места по
    /// ширине не хватает (узкая плавающая панель), уменьшается целиком. `None` — палитра закрыта.
    fn picker_box(&self) -> Option<(f32, f32, f32)> {
        if !self.menu || !self.palette || self.width <= 0.0 {
            return None;
        }
        let (ox, oy, kw) = self.board();
        let gap = self.gap();
        let rows_h = self.row_count().max(1) as f32 * self.row_height();
        // Левая колонка кнопок («↺», «←») и по зазору с каждой стороны от палитры.
        let min_left = ox + kw / 10.0 * MENU_BUTTON_UNITS + gap;
        let max_width = (ox + kw - gap - min_left).max(0.0);
        // Целые размеры: по ним рисуется картинка, и касания считаются от тех же чисел.
        let height = (rows_h - gap * 2.0)
            .min(max_width / color::picker_width(1.0))
            .floor()
            .max(0.0);
        let width = color::picker_width(height).floor();
        let left = (ox + (kw - width) / 2.0).max(min_left);
        let top = oy + self.v_pad() + (rows_h - height) / 2.0;
        Some((left, top, height))
    }

    /// Палец ведёт по части `part` палитры: новый цвет клавиатуры (виден сразу).
    fn pick_color(&mut self, part: i32, x: f32, y: f32) {
        if let Some((left, top, height)) = self.picker_box() {
            self.theme = self.picker.drag(part, x - left, y - top, height);
        }
    }

    /// Значки поверх кнопок: шестерёнки, кисточка, плавающий режим, обновление, слова. Квадрат значка — доля `frac`
    /// меньшей стороны кнопки, по центру; размер и угол целые, чтобы картинка легла на пиксели.
    fn button_icons(&self, palette: &color::Palette) -> Vec<PickerFrame> {
        let mut out = Vec::new();
        for kr in &self.rects {
            let frac = match kr.key.kind {
                // Дубликат «обновления» в ряду ИИ-кнопок (буквы, над «з»): значок помельче, как у соседей.
                KeyKind::UpdateOpen if !self.symbols && !self.menu => 0.58,
                KeyKind::FloatToggle
                | KeyKind::SettingsOpen
                | KeyKind::UpdateOpen
                | KeyKind::ColorOpen
                | KeyKind::WordsOpen => 0.86,
                KeyKind::Settings => 0.62,
                // В ряду ИИ-кнопок значок помельче: кнопка там уже, чем кнопка меню. В меню те же
                // кнопки подписаны эмодзи и значка не имеют.
                KeyKind::ClipOpen | KeyKind::TemplateOpen | KeyKind::AiEmoji if !self.menu => 0.58,
                _ => continue,
            };
            let r = kr.rect;
            let size = ((r.right - r.left).min(r.bottom - r.top) * frac).floor().max(0.0);
            if size < 1.0 {
                continue;
            }
            let n = size as usize;
            let pixels = match kr.key.kind {
                KeyKind::UpdateOpen => icons::update(n, palette.text),
                KeyKind::ColorOpen => icons::brush(n, palette.text),
                KeyKind::WordsOpen => icons::book(n, palette.text),
                KeyKind::ClipOpen => icons::clipboard(n, palette.text),
                KeyKind::TemplateOpen => icons::phrases(n, palette.text),
                KeyKind::AiEmoji => icons::smile(n, palette.text),
                KeyKind::FloatToggle => {
                    // Значок один на оба состояния. Включённый режим — кнопка подсвечена цветом
                    // выделения, значок на ней белый; выключенный — обычная кнопка.
                    let ink = if self.floating { COLOR_TEXT } else { palette.text };
                    icons::float_toggle(n, ink)
                }
                _ => icons::gear(n, palette.text),
            };
            out.push(PickerFrame {
                left: (r.center_x() - size / 2.0).round(),
                top: (r.center_y() - size / 2.0).round(),
                width: n,
                height: n,
                pixels,
            });
        }
        // Линия поверх «З» на кнопке зачёркивания: стоит по центру буквы, а не там, куда её сносит шрифт.
        if let Some(kr) = self.rects.iter().find(|kr| kr.key.kind == KeyKind::Format(8)) {
            let text = 20.0 * self.sp;
            let width = (text * 0.62).round().max(2.0);
            let height = (text * 0.075).round().max(2.0);
            out.push(PickerFrame {
                left: (kr.rect.center_x() - width / 2.0).round(),
                top: (kr.rect.center_y() - height / 2.0).round(),
                width: width as usize,
                height: height as usize,
                pixels: icons::strike(width as usize, height as usize, palette.text),
            });
        }
        out
    }

    fn label_for(&self, key: &Key) -> String {
        match key.kind {
            // Вместо текста — значок (`button_icons`).
            KeyKind::FloatToggle
            | KeyKind::Settings
            | KeyKind::SettingsOpen
            | KeyKind::UpdateOpen
            | KeyKind::ColorOpen
            | KeyKind::WordsOpen => String::new(),
            KeyKind::Char => {
                if self.shift != Shift::Off && !self.symbols {
                    key.label.to_uppercase()
                } else {
                    key.label.clone()
                }
            }
            KeyKind::Enter => self.enter_label().to_string(),
            KeyKind::Space => format!("‹ {} ›", self.lang.name()),
            KeyKind::Shift => {
                if self.shift == Shift::Caps {
                    "⇪".to_string()
                } else {
                    "⇧".to_string()
                }
            }
            KeyKind::AiStyle => match self.ai_style {
                1 => "Разг".to_string(),
                2 => "Офиц".to_string(),
                3 => "Лит".to_string(),
                _ => key.label.clone(),
            },
            KeyKind::ModelNext if !self.model_label.is_empty() => self.model_label.clone(),
            _ => key.label.clone(),
        }
    }

    /// Подсказка долгого нажатия («ё» над «е»), с учётом Shift.
    fn hint_for(&self, key: &Key) -> String {
        match key.alt {
            Some(alt) if key.kind == KeyKind::Char => {
                if self.shift != Shift::Off {
                    alt.to_uppercase().collect::<String>()
                } else {
                    alt.to_string()
                }
            }
            _ => String::new(),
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
        let palette = color::palette(self.theme);
        let keys: Vec<DrawKey> = self
            .rects
            .iter()
            .enumerate()
            .map(|(idx, kr)| {
                let is_pressed = self.pressed.iter().any(|p| p.1 == idx);
                let color = if is_pressed {
                    palette.pressed
                } else if kr.key.kind == KeyKind::Shift && self.shift != Shift::Off {
                    COLOR_KEY_ACCENT
                } else if kr.key.kind == KeyKind::FloatToggle && self.floating {
                    COLOR_KEY_ACCENT
                } else if matches!(kr.key.kind, KeyKind::Format(b) if self.format & b != 0)
                    || (kr.key.kind == KeyKind::FormatOpen && self.format != 0)
                    || (kr.key.kind == KeyKind::MenuDrop && self.drop_open)
                {
                    COLOR_KEY_ACCENT
                } else if matches!(
                    kr.key.kind,
                    KeyKind::Char
                        | KeyKind::Space
                        | KeyKind::FloatToggle
                        | KeyKind::SettingsOpen
                        | KeyKind::ColorOpen
                        | KeyKind::ResizeOpen
                        | KeyKind::UpdateOpen
                        | KeyKind::ClipOpen
                        | KeyKind::ClipItem(_)
                        | KeyKind::TemplateOpen
                        | KeyKind::WordsOpen
                        | KeyKind::AiOpen
                        | KeyKind::AiContinue
                        | KeyKind::AiFix
                        | KeyKind::AiRewrite
                        | KeyKind::AiTask
                        | KeyKind::AiEmoji
                        | KeyKind::AiStyle
                        | KeyKind::ModelNext
                        | KeyKind::MenuDrop
                        | KeyKind::Stub
                        | KeyKind::FormatOpen
                        | KeyKind::Format(_)
                        | KeyKind::TemplateItem(_)
                ) {
                    palette.key
                } else {
                    palette.special
                };
                let label = self.label_for(&kr.key);
                let small = label.chars().count() > 1 && !matches!(kr.key.kind, KeyKind::Format(_));
                let hint = self.hint_for(&kr.key);
                DrawKey {
                    rect: kr.rect,
                    color,
                    label,
                    small,
                    hint,
                }
            })
            .collect();
        // Линию рисуем только когда палец уже вышел за первую букву (это точно свайп).
        let trail: Vec<(f32, f32)> = match &self.glide {
            Some(g) if g.active => g.points.iter().map(|p| (p.x, p.y)).collect(),
            _ => Vec::new(),
        };
        // Ручка плавающей панели или, при изменении размера, вкладка хвостика.
        let grip = self
            .handle_rect()
            .or_else(|| self.tail_rect().filter(|_| self.resizing));
        let handle = grip.map(|h| {
            // «Таблетка» по центру ручки: 36 × 4 dp.
            let (w, t) = (36.0 * self.density, 4.0 * self.density);
            Rect {
                left: h.center_x() - w / 2.0,
                top: h.center_y() - t / 2.0,
                right: h.center_x() + w / 2.0,
                bottom: h.center_y() + t / 2.0,
            }
        });
        Frame {
            width: self.width,
            height: self.height,
            bg: palette.bg,
            text_color: palette.text,
            corner: self.corner(),
            big_text: 20.0 * self.sp,
            small_text: 14.0 * self.sp,
            hint_text: 11.0 * self.sp,
            hint_color: palette.hint,
            keys,
            trail,
            trail_color: palette.trail,
            trail_width: TRAIL_WIDTH_DP * self.density,
            panel: self.panel_rect(),
            panel_corner: self.corner() * 2.0,
            handle,
            handle_color: palette.handle,
            icons: self.button_icons(&palette),
            picker: self.picker_box().map(|(left, top, height)| {
                let w = color::picker_width(height).floor() as usize;
                let h = height as usize;
                PickerFrame {
                    left,
                    top,
                    width: w,
                    height: h,
                    pixels: self.picker.pixels(w, h),
                }
            }),
            body_top: self.tail_space(),
            tail: self.tail_rect().map(|t| Rect {
                bottom: t.bottom + self.corner() * 2.0,
                ..t
            }),
        }
    }

    fn key_at(&self, x: f32, y: f32) -> Option<usize> {
        self.rects.iter().rposition(|kr| kr.hit.contains(x, y))
    }

    /// Одно касание одного пальца. `now` — время события в мс (uptime).
    ///
    /// Ряд оформления закрывается после любой другой кнопки (само оформление остаётся включённым).
    /// Не в момент касания, а когда пальцы подняты: иначе клавиши сместились бы под свайпом.
    /// Если от этого или от самой кнопки (цифры, меню) изменилась высота клавиатуры,
    /// выставляется `relayout` — без него окно осталось бы прежним, с пустой полосой снизу.
    pub fn touch(
        &mut self,
        action: TouchAction,
        id: i32,
        x: f32,
        y: f32,
        now: i64,
        fx: &mut Vec<Effect>,
    ) -> Outcome {
        let space = self.tail_space() + self.strip_space();
        let mut out = self.touch_keys(action, id, x, y, now, fx);
        let lifted = matches!(action, TouchAction::Up | TouchAction::Cancel);
        if self.format_close && lifted && self.pressed.is_empty() && self.glide.is_none() {
            self.format_close = false;
            self.format_open = false;
            self.rebuild_rects();
            out.invalidate = true;
        }
        if self.drop_close && lifted && self.pressed.is_empty() && self.glide.is_none() {
            self.drop_close = false;
            self.drop_open = false;
            self.rebuild_rects();
            out.invalidate = true;
        }
        if (self.tail_space() + self.strip_space() - space).abs() > f32::EPSILON {
            out.relayout = true;
        }
        out
    }

    fn touch_keys(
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
                // Хвостик изменения размера: палец тянет его вверх или вниз, клавиши не нажимаются.
                if self.resizing && self.resize_drag.is_none() {
                    if let Some(hit) = self.tail_hit() {
                        if hit.contains(x, y) {
                            self.resize_drag = Some(ResizeDrag {
                                id,
                                start_y: y + self.screen_dy,
                                start_scale: self.scale_eff(),
                                moved: false,
                            });
                            fx.push(Effect::Haptic);
                            out.invalidate = true;
                            return out;
                        }
                    }
                }
                // Ручка плавающей панели: палец тянет панель, клавиши не нажимаются.
                if self.drag.is_none() {
                    if let (Some(handle), Some(panel)) = (self.handle_rect(), self.panel_rect()) {
                        if handle.contains(x, y) {
                            self.drag = Some(Drag {
                                id,
                                dx: x - panel.left,
                                dy: y - panel.top,
                            });
                            fx.push(Effect::Haptic);
                            out.invalidate = true;
                            return out;
                        }
                    }
                }
                // Палитра выбора цвета: палец ведёт по бегунку или кругу, клавиши не нажимаются.
                if self.picker_drag.is_none() {
                    if let Some((left, top, height)) = self.picker_box() {
                        let part = self.picker.hit(x - left, y - top, height);
                        if part != color::PART_NONE {
                            self.picker_drag = Some((id, part));
                            self.pick_color(part, x, y);
                            out.invalidate = true;
                            return out;
                        }
                    }
                }
                // Панель шаблонов длиннее экрана: палец, начавший на ней, может потянуть её (прокрутка);
                // если не потянул, это обычное касание карточки.
                if self.tmpl_drag.is_none() && self.tmpl_max_row() > 0 {
                    if let Some(panel) = self.tmpl_panel() {
                        if panel.contains(x, y) {
                            self.tmpl_drag = Some((id, y, self.tmpl_row, false));
                        }
                    }
                }
                if let Some(idx) = self.key_at(x, y) {
                    self.pressed.retain(|p| p.0 != id);
                    self.pressed.push((id, idx));
                    fx.push(Effect::Haptic);
                    let kind = self.rects[idx].key.kind;
                    if self.format_open && !matches!(kind, KeyKind::FormatOpen | KeyKind::Format(_))
                    {
                        self.format_close = true;
                    }
                    // Выпадающее меню закрывается после любой кнопки, кроме своей «≡».
                    if self.drop_open && kind != KeyKind::MenuDrop {
                        self.drop_close = true;
                    }
                    if kind == KeyKind::Backspace {
                        self.backspace(fx);
                        self.repeat_pointer = Some(id);
                        self.repeat_due = now + REPEAT_DELAY_MS;
                        out.start_tick = true;
                    }
                    if kind == KeyKind::Space {
                        self.space_anchor = Some((id, x));
                    }
                    if self.rects[idx].key.alt.is_some()
                        || matches!(kind, KeyKind::ClipItem(_) | KeyKind::TemplateItem(_))
                    {
                        self.long_press = Some((id, idx, now + LONG_PRESS_MS));
                        out.start_tick = true;
                    }
                    if self.glide.is_none() && self.starts_glide(idx) {
                        self.glide = Some(Glide {
                            id,
                            active: false,
                            points: vec![GlidePoint { x, y, t: now }],
                        });
                    }
                    out.invalidate = true;
                }
            }
            TouchAction::Move => {
                if let Some(d) = &self.resize_drag {
                    if d.id == id {
                        let (start_y, start_scale) = (d.start_y, d.start_scale);
                        // Положение пальца берём на экране: окно клавиатуры растёт, и его координаты съезжают.
                        let dy = (y + self.screen_dy) - start_y;
                        let moved = d.moved || dy.abs() >= RESIZE_SLOP_DP * self.density;
                        if let Some(d) = self.resize_drag.as_mut() {
                            d.moved = moved;
                        }
                        if moved {
                            let rows = self.row_count().max(1) as f32;
                            // Палец вверх (dy < 0) — выше клавиатура.
                            let scale = (start_scale - dy / (self.base_row_height() * rows))
                                .clamp(SCALE_MIN, self.scale_max());
                            if (scale - self.scale).abs() > 1e-4 {
                                self.scale = scale;
                                self.rebuild_rects();
                                out.relayout = true;
                            }
                        }
                        out.invalidate = true;
                        return out;
                    }
                }
                if let Some((pid, part)) = self.picker_drag {
                    if pid == id {
                        self.pick_color(part, x, y);
                        out.invalidate = true;
                        return out;
                    }
                }
                if let Some(d) = &self.drag {
                    if d.id == id {
                        let (left, top) = (x - d.dx, y - d.dy);
                        self.drag_to(left, top);
                        out.invalidate = true;
                        return out;
                    }
                }
                if let Some((did, start_y, start_row, active)) = self.tmpl_drag {
                    if did == id {
                        let dy = y - start_y;
                        if active || dy.abs() >= TMPL_SCROLL_SLOP_DP * self.density {
                            if !active {
                                // Это прокрутка: карточка под пальцем больше не нажимается.
                                self.pressed.retain(|p| p.0 != id);
                                self.long_press = None;
                                self.tmpl_drag = Some((did, start_y, start_row, true));
                            }
                            if let Some(area) = self.clip_area() {
                                let cell_h = (area.bottom - area.top) / CLIP_PER_COLUMN as f32;
                                // Палец вверх (dy < 0) — к следующим рядам; ряд сдвигается на высоту карточки.
                                let steps = (-dy / cell_h).round() as i32;
                                let row = (start_row as i32 + steps)
                                    .clamp(0, self.tmpl_max_row() as i32)
                                    as usize;
                                if row != self.tmpl_row {
                                    self.tmpl_row = row;
                                    self.rebuild_rects();
                                }
                            }
                            out.invalidate = true;
                            return out;
                        }
                    }
                }
                if let Some(g) = self.glide.as_mut() {
                    if g.id == id && g.points.len() < MAX_GLIDE_POINTS {
                        g.points.push(GlidePoint { x, y, t: now });
                    }
                    // Идёт свайп: линия за пальцем должна дорисоваться.
                    if g.id == id && g.active {
                        out.invalidate = true;
                    }
                }
                if let Some(pos) = self.pressed.iter().position(|p| p.0 == id) {
                    let idx = self.pressed[pos].1;
                    let kind = self.rects[idx].key.kind;
                    if kind == KeyKind::Space {
                        // Палец на пробеле: горизонтальный свайп меняет язык, уход вверх/вниз отменяет нажатие.
                        let hit = self.rects[idx].hit;
                        let dx = match self.space_anchor {
                            Some((aid, ax)) if aid == id => x - ax,
                            _ => 0.0,
                        };
                        if dx.abs() >= LANG_SWIPE_DP * self.density {
                            self.space_anchor = None;
                            let target = if dx < 0.0 {
                                self.lang.next()
                            } else {
                                self.lang.prev()
                            };
                            if self.set_lang(target) {
                                fx.push(Effect::LangChanged(target.code()));
                                fx.push(Effect::Haptic);
                            }
                            out.invalidate = true;
                        } else if y < hit.top || y >= hit.bottom {
                            self.pressed.remove(pos);
                            self.space_anchor = None;
                            out.invalidate = true;
                        }
                    } else {
                        let current = self.key_at(x, y);
                        if current != Some(idx) {
                            self.pressed.remove(pos);
                            // Палец ушёл с буквы: это свайп (если он начался на букве).
                            if let Some(g) = self.glide.as_mut() {
                                if g.id == id {
                                    g.active = true;
                                }
                            }
                            if self.repeat_pointer == Some(id) {
                                self.stop_repeat();
                            }
                            if matches!(self.long_press, Some((lid, _, _)) if lid == id) {
                                self.long_press = None;
                            }
                            out.invalidate = true;
                        }
                    }
                }
            }
            TouchAction::Up => {
                if matches!(&self.resize_drag, Some(d) if d.id == id) {
                    let moved = self.resize_drag.as_ref().map_or(false, |d| d.moved);
                    self.resize_drag = None;
                    if moved {
                        // Размер выбран: запоминаем. Хвостик остаётся, можно подправить.
                        fx.push(Effect::ScaleChanged(self.scale_permille()));
                    } else {
                        // Короткое касание хвостика — готово, он убирается.
                        self.resizing = false;
                        self.rebuild_rects();
                    }
                    out.invalidate = true;
                    out.relayout = true;
                    return out;
                }
                if matches!(self.picker_drag, Some((pid, _)) if pid == id) {
                    self.picker_drag = None;
                    fx.push(Effect::ColorChanged(self.theme));
                    out.invalidate = true;
                    return out;
                }
                if matches!(&self.drag, Some(d) if d.id == id) {
                    self.drag = None;
                    let (px, py) = self.float_pos_permille();
                    fx.push(Effect::FloatMoved(px, py));
                    out.invalidate = true;
                    out.relayout = true;
                    return out;
                }
                if let Some((did, _, _, active)) = self.tmpl_drag {
                    if did == id {
                        self.tmpl_drag = None;
                        if active {
                            // Прокрутка закончилась: карточка под пальцем не вставляется.
                            out.invalidate = true;
                            return out;
                        }
                    }
                }
                let glide = if matches!(&self.glide, Some(g) if g.id == id) {
                    self.glide.take()
                } else {
                    None
                };
                if self.repeat_pointer == Some(id) {
                    self.stop_repeat();
                }
                if matches!(self.long_press, Some((lid, _, _)) if lid == id) {
                    self.long_press = None;
                }
                if matches!(self.space_anchor, Some((aid, _)) if aid == id) {
                    self.space_anchor = None;
                }
                if let Some(pos) = self.pressed.iter().position(|p| p.0 == id) {
                    let (_, idx) = self.pressed.remove(pos);
                    let kind = self.rects[idx].key.kind;
                    if kind != KeyKind::Backspace {
                        self.key_up(idx, fx);
                    }
                    // Появился хвостик: окно клавиатуры стало выше.
                    if kind == KeyKind::ResizeOpen {
                        out.relayout = true;
                    }
                }
                // Закончился свайп: слово по траектории (короткое касание сюда не попадает).
                if let Some(mut g) = glide {
                    if g.active {
                        if g.points.len() < MAX_GLIDE_POINTS {
                            g.points.push(GlidePoint { x, y, t: now });
                        }
                        match self.slipped_key(&g.points) {
                            // Палец при нажатии лишь соскользнул за край клавиши: это та же буква.
                            Some(idx) => self.key_up(idx, fx),
                            None => self.finish_glide(&g.points, fx),
                        }
                    }
                }
                // Перерисовать всегда: после долгого нажатия или смены языка палец ещё держит «пустое» место.
                out.invalidate = true;
            }
            TouchAction::Cancel => {
                if let Some(d) = self.resize_drag.take() {
                    if d.moved {
                        fx.push(Effect::ScaleChanged(self.scale_permille()));
                    }
                    out.relayout = true;
                }
                if self.picker_drag.take().is_some() {
                    fx.push(Effect::ColorChanged(self.theme));
                }
                if self.drag.take().is_some() {
                    let (px, py) = self.float_pos_permille();
                    fx.push(Effect::FloatMoved(px, py));
                    out.relayout = true;
                }
                self.stop_repeat();
                self.long_press = None;
                self.space_anchor = None;
                self.glide = None;
                self.tmpl_drag = None;
                self.pressed.clear();
                out.invalidate = true;
            }
        }
        out
    }

    /// Вызывается по таймеру, пока есть повтор или ждёт долгое нажатие. `true` — таймер нужен и дальше.
    pub fn tick(&mut self, now: i64, fx: &mut Vec<Effect>) -> bool {
        if let Some((id, idx, due)) = self.long_press {
            if now >= due {
                self.long_press = None;
                self.fire_long_press(id, idx, fx);
            }
        }
        if self.repeat_pointer.is_some() && now >= self.repeat_due {
            self.backspace(fx);
            self.repeat_due = now + REPEAT_INTERVAL_MS;
        }
        self.repeat_pointer.is_some() || self.long_press.is_some()
    }

    /// Долгое нажатие сработало: вводим дополнительный символ клавиши («ё», «ъ»).
    fn fire_long_press(&mut self, id: i32, idx: usize, fx: &mut Vec<Effect>) {
        // Долгое нажатие на карточку буфера обмена убирает запись (касание при отпускании не вставит её).
        if let Some(KeyKind::ClipItem(n)) = self.rects.get(idx).map(|kr| kr.key.kind) {
            if self.pressed.iter().any(|p| p.0 == id && p.1 == idx) {
                self.pressed.retain(|p| p.0 != id);
                fx.push(Effect::Haptic);
                fx.push(Effect::ClipDelete(n));
            }
            return;
        }
        // Долгое нажатие на карточку шаблона открывает её редактор (и тоже не вставляет шаблон).
        if let Some(KeyKind::TemplateItem(n)) = self.rects.get(idx).map(|kr| kr.key.kind) {
            if self.pressed.iter().any(|p| p.0 == id && p.1 == idx) {
                self.pressed.retain(|p| p.0 != id);
                fx.push(Effect::Haptic);
                fx.push(Effect::TemplateEdit(n));
            }
            return;
        }
        let alt = match self.rects.get(idx).and_then(|kr| kr.key.alt) {
            Some(alt) => alt,
            None => return,
        };
        // Палец должен всё ещё держать эту клавишу.
        if !self.pressed.iter().any(|p| p.0 == id && p.1 == idx) {
            return;
        }
        // Клавишу «отпускаем» без ввода основной буквы: при поднятии пальца ничего не добавится.
        self.pressed.retain(|p| p.0 != id);
        if matches!(&self.glide, Some(g) if g.id == id) {
            self.glide = None;
        }
        let text = if self.shift != Shift::Off {
            alt.to_uppercase().collect::<String>()
        } else {
            alt.to_string()
        };
        fx.push(Effect::Haptic);
        self.track_typed(&text, fx);
        self.commit_typed(text, fx);
        if self.shift == Shift::Once {
            self.shift = Shift::Off;
        }
    }

    /// Может ли касание этой клавиши стать началом свайпа: только буква алфавита на
    /// буквенной раскладке (не цифры, не знаки препинания, не служебные клавиши).
    fn starts_glide(&self, idx: usize) -> bool {
        if self.symbols {
            return false;
        }
        self.starts_glide_key(&self.rects[idx].key)
    }

    /// Центры букв текущей раскладки и ширина клавиши для декодера свайпа.
    /// `None` на раскладке символов или пока клавиатура без размеров.
    pub fn glide_geometry(&self) -> Option<decoder::Geometry> {
        if self.symbols {
            return None;
        }
        let mut keys: Vec<(char, f32, f32)> = Vec::new();
        let mut unit = 0.0f32;
        for kr in &self.rects {
            if !self.starts_glide_key(&kr.key) {
                continue;
            }
            let (x, y) = (kr.hit.center_x(), kr.hit.center_y());
            if unit <= 0.0 {
                unit = kr.hit.right - kr.hit.left;
            }
            for c in kr.key.label.chars().flat_map(|c| c.to_lowercase()) {
                keys.push((c, x, y));
            }
            // «ё» — на «е», «ъ» — на «ь»: у слова тот же путь, что и без них.
            if let Some(alt) = kr.key.alt {
                for c in alt.to_lowercase() {
                    keys.push((c, x, y));
                }
            }
        }
        if keys.is_empty() || unit <= 0.0 {
            None
        } else {
            Some(decoder::Geometry::new(&keys, unit))
        }
    }

    /// Буква алфавита (а не «,», «.» и не служебная клавиша).
    fn starts_glide_key(&self, key: &Key) -> bool {
        key.kind == KeyKind::Char && key.label.chars().next().map_or(false, |c| c.is_alphabetic())
    }

    #[cfg(test)]
    fn test_dictionary(&self) -> Option<&Dictionary> {
        self.test_dict.as_ref()
    }

    #[cfg(not(test))]
    fn test_dictionary(&self) -> Option<&Dictionary> {
        None
    }

    /// Лучшее слово словаря текущего языка для траектории.
    fn decode_glide(&self, geo: &decoder::Geometry, pts: &[(f32, f32)]) -> Option<String> {
        if let Some(dict) = self.test_dictionary() {
            return decoder::best_with_user(geo, dict, self.test_user_dictionary(), pts);
        }
        // Основного словаря может не быть (не загрузился) — личные слова всё равно работают.
        dictionary::with_all(self.lang, |main, user| {
            let empty = Dictionary::default();
            decoder::best_with_user(geo, main.unwrap_or(&empty), user, pts)
        })
    }

    #[cfg(test)]
    fn test_user_dictionary(&self) -> Option<&Dictionary> {
        self.test_user.as_ref()
    }

    #[cfg(not(test))]
    fn test_user_dictionary(&self) -> Option<&Dictionary> {
        None
    }

    /// Клавиша начала жеста, если он слишком короткий для свайпа (декодер такие отбрасывает).
    fn slipped_key(&self, points: &[GlidePoint]) -> Option<usize> {
        let unit = self.glide_geometry()?.unit();
        let length: f32 = points
            .windows(2)
            .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
            .sum();
        if length >= decoder::MIN_GLIDE_KEYS * unit {
            return None;
        }
        let first = points.first()?;
        self.key_at(first.x, first.y)
    }

    /// Свайп закончен: ввести лучшее слово (с учётом Shift). Пробел после него откладывается
    /// до следующего ввода; перед ним самим ставится отложенный пробел предыдущего слова.
    fn finish_glide(&mut self, points: &[GlidePoint], fx: &mut Vec<Effect>) {
        let Some(geo) = self.glide_geometry() else {
            return;
        };
        let pts: Vec<(f32, f32)> = points.iter().map(|p| (p.x, p.y)).collect();
        let Some(word) = self.decode_glide(&geo, &pts) else {
            return;
        };
        // Слово введено свайпом целиком: набранное по буквам до него не запоминаем.
        self.typed.clear();
        let text = match self.shift {
            Shift::Off => word,
            Shift::Once => {
                let mut cs = word.chars();
                match cs.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + cs.as_str(),
                    None => String::new(),
                }
            }
            Shift::Caps => word.to_uppercase(),
        };
        if self.shift == Shift::Once {
            self.shift = Shift::Off;
        }
        let next = self.auto_space.then(|| text.clone());
        let previous = std::mem::replace(&mut self.space_after, next);
        self.swiped = Some(SwipedWord {
            word: text.clone(),
            after: previous.clone(),
        });
        match previous {
            Some(after) => fx.push(Effect::CommitSpaced { after, text }),
            None if self.auto_space => fx.push(Effect::CommitGlide(text)),
            None => fx.push(Effect::Commit(text)),
        }
    }

    /// Ввести символ, набранный нажатием, с учётом отложенного пробела: знак препинания
    /// встаёт вплотную (пробел ждёт дальше), перед буквой, цифрой или «(» пробел ставится,
    /// перед прочими символами («-», «@», кавычки) — нет.
    fn commit_typed(&mut self, text: String, fx: &mut Vec<Effect>) {
        self.swiped = None;
        match self.space_after.take() {
            Some(mut after) if text.chars().all(|c| ".,!?;:…)".contains(c)) => {
                after.push_str(&text);
                self.space_after = Some(after);
                fx.push(Effect::Commit(text));
            }
            Some(after) if text.starts_with(|c: char| c.is_alphanumeric() || c == '(') => {
                fx.push(Effect::CommitSpaced { after, text });
            }
            _ => fx.push(Effect::Commit(text)),
        }
    }

    fn key_up(&mut self, idx: usize, fx: &mut Vec<Effect>) {
        let kind = self.rects[idx].key.kind;
        match kind {
            KeyKind::Char => {
                let text = self.label_for(&self.rects[idx].key);
                self.track_typed(&text, fx);
                self.commit_typed(text, fx);
                if self.shift == Shift::Once {
                    self.shift = Shift::Off;
                }
            }
            KeyKind::Space => {
                self.end_word(fx);
                self.space_after = None;
                self.swiped = None;
                fx.push(Effect::Commit(" ".to_string()));
            }
            KeyKind::Enter => {
                self.end_word(fx);
                self.space_after = None;
                self.swiped = None;
                fx.push(self.enter_effect());
            }
            KeyKind::Shift => {
                self.shift = match self.shift {
                    Shift::Off => Shift::Once,
                    Shift::Once => Shift::Caps,
                    Shift::Caps => Shift::Off,
                };
            }
            KeyKind::ToSymbols => {
                self.end_word(fx);
                self.symbols = true;
                self.rebuild_rects();
            }
            KeyKind::ToLetters => {
                self.symbols = false;
                self.rebuild_rects();
            }
            KeyKind::Settings => {
                self.menu = true;
                self.palette = false;
                self.rebuild_rects();
            }
            KeyKind::MenuBack => {
                // Из палитры, буфера обмена и шаблонов — в меню, из меню — на раскладку знаков;
                // из панели, открытой с ряда ИИ-кнопок, — сразу на клавиатуру.
                if self.palette || self.clip || self.tmpl {
                    self.palette = false;
                    self.clip = false;
                    self.tmpl = false;
                    // Панель открыта кнопкой из ряда ИИ-кнопок: меню тут не было, назад — на клавиатуру.
                    if self.panel_from_row {
                        self.panel_from_row = false;
                        self.menu = false;
                    }
                } else {
                    self.menu = false;
                }
                self.rebuild_rects();
            }
            KeyKind::SettingsOpen => {
                fx.push(Effect::OpenSettings);
            }
            KeyKind::UpdateOpen => {
                fx.push(Effect::CheckUpdate);
            }
            KeyKind::AiOpen => {
                fx.push(Effect::OpenAi);
            }
            KeyKind::AiContinue
            | KeyKind::AiFix
            | KeyKind::AiRewrite
            | KeyKind::AiTask
            | KeyKind::AiEmoji => {
                // Текст сейчас изменит нейросеть: набранное и свайп-слово забываем.
                self.typed.clear();
                self.swiped = None;
                self.space_after = None;
                fx.push(match kind {
                    KeyKind::AiFix => Effect::AiFix,
                    KeyKind::AiRewrite => Effect::AiRewrite,
                    KeyKind::AiTask => Effect::AiTask,
                    KeyKind::AiEmoji => Effect::AiEmoji,
                    _ => Effect::AiContinue,
                });
            }
            KeyKind::AiStyle => {
                // По кругу: разговорный → литературный → официальный.
                self.ai_style = match self.ai_style {
                    1 => 3,
                    3 => 2,
                    _ => 1,
                };
                fx.push(Effect::AiStyle(self.ai_style));
            }
            KeyKind::Stub => {}
            KeyKind::FormatOpen => {
                self.format_open = !self.format_open;
                self.drop_open = false;
                self.rebuild_rects();
            }
            KeyKind::MenuDrop => {
                self.drop_open = !self.drop_open;
                self.drop_close = false;
                self.format_open = false;
                self.rebuild_rects();
            }
            KeyKind::ModelNext => {
                fx.push(Effect::ModelNext);
            }
            KeyKind::Format(bit) => {
                self.typed.clear();
                fx.push(Effect::Format(bit));
            }
            KeyKind::WordsOpen => {
                fx.push(Effect::OpenWords);
            }
            KeyKind::ClipOpen => {
                // Меню не открыто: кнопка стоит в ряду ИИ-кнопок, панель встаёт поверх клавиатуры.
                if !self.menu {
                    self.menu = true;
                    self.panel_from_row = true;
                }
                self.clip = true;
                self.tmpl = false;
                self.palette = false;
                self.rebuild_rects();
            }
            KeyKind::TemplateOpen => {
                if !self.menu {
                    self.menu = true;
                    self.panel_from_row = true;
                }
                self.tmpl = true;
                self.tmpl_row = 0;
                self.clip = false;
                self.palette = false;
                self.rebuild_rects();
            }
            KeyKind::TemplateAdd => {
                fx.push(Effect::TemplateAdd);
            }
            KeyKind::TemplateItem(n) => {
                // Шаблон вставляется, панель и меню закрываются: назад к буквам.
                self.typed.clear();
                self.space_after = None;
                self.swiped = None;
                self.menu = false;
                self.panel_from_row = false;
                self.tmpl = false;
                self.symbols = false;
                self.rebuild_rects();
                fx.push(Effect::TemplatePaste(n));
            }
            KeyKind::ClipClear => {
                fx.push(Effect::ClipClear);
            }
            KeyKind::ClipItem(n) => {
                // Запись вставляется, панель и меню закрываются: назад к буквам.
                self.typed.clear();
                self.space_after = None;
                self.swiped = None;
                self.menu = false;
                self.panel_from_row = false;
                self.clip = false;
                self.symbols = false;
                self.rebuild_rects();
                fx.push(Effect::ClipPaste(n));
            }
            KeyKind::ColorOpen => {
                // Меню не открыто: кнопка стоит в выпадающем меню, палитра встаёт поверх клавиатуры,
                // а «←» вернёт сразу на клавиатуру.
                if !self.menu {
                    self.menu = true;
                    self.panel_from_row = true;
                }
                self.palette = true;
                self.picker.set(self.theme);
                self.rebuild_rects();
            }
            KeyKind::ResizeOpen => {
                // Меню закрывается, над клавиатурой появляется хвостик.
                self.menu = false;
                self.palette = false;
                self.symbols = false;
                self.resizing = true;
                self.rebuild_rects();
            }
            KeyKind::ColorReset => {
                self.theme = 0;
                self.picker.set(0);
                fx.push(Effect::ColorChanged(0));
            }
            KeyKind::FloatToggle => {
                self.floating = !self.floating;
                self.drag = None;
                self.rebuild_rects();
                fx.push(Effect::FloatingChanged(self.floating));
            }
            KeyKind::Backspace | KeyKind::Spacer => {}
        }
    }

    /// Одно срабатывание Backspace (нажатие или повтор): сразу после свайпа убирает всё слово,
    /// иначе — один символ.
    fn backspace(&mut self, fx: &mut Vec<Effect>) {
        self.typed.pop();
        match self.swiped.take() {
            Some(SwipedWord { word, after }) => {
                // Пробел перед следующим вводом снова нужен, как до удалённого слова.
                self.space_after = after.clone();
                fx.push(Effect::DeleteWord {
                    word,
                    after: after.unwrap_or_default(),
                });
            }
            None => {
                self.space_after = None;
                fx.push(Effect::SendKey(KEYCODE_DEL));
            }
        }
    }

    fn stop_repeat(&mut self) {
        self.repeat_pointer = None;
    }

    /// Введён символ по нажатию: буква продолжает набираемое слово, всё остальное
    /// (знак, цифра, раскладка символов) его заканчивает.
    fn track_typed(&mut self, text: &str, fx: &mut Vec<Effect>) {
        if !self.symbols && !text.is_empty() && text.chars().all(|c| c.is_alphabetic()) {
            self.typed.push_str(&text.to_lowercase());
            if self.typed.chars().count() > MAX_LEARN_LEN {
                self.typed.clear();
            }
        } else {
            self.end_word(fx);
        }
    }

    /// Слово, набранное по буквам, закончено: если его можно запомнить — отдаём в личный словарь.
    fn end_word(&mut self, fx: &mut Vec<Effect>) {
        let word = std::mem::take(&mut self.typed);
        if !self.learning || self.ime_options & IME_FLAG_NO_PERSONALIZED_LEARNING != 0 {
            return;
        }
        // «ё» в словарях заменена на «е» (одна клавиша).
        let word: String = word.chars().map(|c| if c == 'ё' { 'е' } else { c }).collect();
        let len = word.chars().count();
        if !(MIN_LEARN_LEN..=MAX_LEARN_LEN).contains(&len) {
            return;
        }
        // Запоминаем только то, что можно потом ввести свайпом: у каждой буквы есть клавиша.
        let Some(geo) = self.glide_geometry() else {
            return;
        };
        if geo.key_path(&word).is_none() {
            return;
        }
        fx.push(Effect::LearnWord(word, self.lang.code()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Английская раскладка (большинство тестов написаны на ней).
    fn kb() -> Keyboard {
        kb_lang(Lang::En)
    }

    fn kb_lang(lang: Lang) -> Keyboard {
        let mut k = Keyboard::new(1.0, 1.0);
        k.set_lang(lang);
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

    #[test]
    fn floating_keys_follow_panel_when_inset_changes() {
        let mut k = kb_floating();
        assert!(k.set_inset(120));
        let panel = k.panel_rect().unwrap();
        for kr in &k.rects {
            assert!(kr.hit.top >= panel.top + k.float_handle_h() - 0.01);
            assert!(kr.hit.bottom <= panel.bottom + 0.01);
        }
    }

    // ---------------------------------------------------------------- русский язык

    #[test]
    fn russian_is_default_language() {
        let k = Keyboard::new(1.0, 1.0);
        assert_eq!(k.lang(), Lang::Ru);
    }

    #[test]
    fn russian_letters_commit_cyrillic() {
        let mut k = kb_lang(Lang::Ru);
        assert!(tap(&mut k, "й").contains(&commit("й")));
        tap(&mut k, "⇧");
        assert!(tap(&mut k, "я").contains(&commit("Я")));
    }

    #[test]
    fn space_label_shows_language() {
        let mut k = kb_lang(Lang::Ru);
        let label = |k: &Keyboard| {
            k.frame()
                .keys
                .iter()
                .find(|d| d.label.contains('‹'))
                .map(|d| d.label.clone())
        };
        assert_eq!(label(&k), Some("‹ Русский ›".to_string()));
        k.set_lang(Lang::En);
        assert_eq!(label(&k), Some("‹ English ›".to_string()));
    }

    // ------------------------------------------------------ свайп по пробелу

    fn space_swipe(k: &mut Keyboard, dx: f32) -> Vec<Effect> {
        let (x, y) = center(k, " ");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Move, 1, x + dx / 2.0, y, 5, &mut fx);
        k.touch(TouchAction::Move, 1, x + dx, y, 10, &mut fx);
        k.touch(TouchAction::Up, 1, x + dx, y, 15, &mut fx);
        fx
    }

    #[test]
    fn swipe_left_on_space_switches_language() {
        let mut k = kb_lang(Lang::Ru);
        let fx = space_swipe(&mut k, -120.0);
        assert_eq!(k.lang(), Lang::En);
        assert!(fx.contains(&Effect::LangChanged(Lang::En.code())));
        assert!(!fx.contains(&commit(" ")), "после свайпа пробел не вводится");
        // Раскладка действительно английская.
        assert!(tap(&mut k, "q").contains(&commit("q")));
    }

    #[test]
    fn swipe_right_on_space_switches_back() {
        let mut k = kb_lang(Lang::En);
        let fx = space_swipe(&mut k, 120.0);
        assert_eq!(k.lang(), Lang::Ru);
        assert!(fx.contains(&Effect::LangChanged(Lang::Ru.code())));
        assert!(tap(&mut k, "й").contains(&commit("й")));
    }

    #[test]
    fn one_swipe_switches_only_once() {
        let mut k = kb_lang(Lang::Ru);
        let (x, y) = center(&k, " ");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        for i in 1..=10 {
            k.touch(TouchAction::Move, 1, x - 30.0 * i as f32, y, i, &mut fx);
        }
        k.touch(TouchAction::Up, 1, x - 300.0, y, 20, &mut fx);
        let switches = fx.iter().filter(|e| matches!(e, Effect::LangChanged(_))).count();
        assert_eq!(switches, 1);
        assert_eq!(k.lang(), Lang::En);
    }

    #[test]
    fn short_move_on_space_still_types_space() {
        let mut k = kb_lang(Lang::Ru);
        let fx = space_swipe(&mut k, 10.0);
        assert_eq!(k.lang(), Lang::Ru);
        assert!(fx.contains(&commit(" ")));
    }

    #[test]
    fn leaving_space_vertically_cancels() {
        let mut k = kb_lang(Lang::Ru);
        let (x, y) = center(&k, " ");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Move, 1, x, y - 200.0, 5, &mut fx);
        k.touch(TouchAction::Up, 1, x, y - 200.0, 10, &mut fx);
        assert!(!fx.contains(&commit(" ")));
        assert_eq!(k.lang(), Lang::Ru);
    }

    #[test]
    fn language_survives_reset() {
        let mut k = kb_lang(Lang::Ru);
        space_swipe(&mut k, -120.0);
        k.reset(0);
        assert_eq!(k.lang(), Lang::En);
    }

    // ---------------------------------------------------- долгое нажатие («ё», «ъ»)

    #[test]
    fn short_tap_on_e_types_e() {
        let mut k = kb_lang(Lang::Ru);
        assert!(tap(&mut k, "е").contains(&commit("е")));
    }

    #[test]
    fn long_press_e_types_yo_instead_of_e() {
        let mut k = kb_lang(Lang::Ru);
        let (x, y) = center(&k, "е");
        let mut fx = Vec::new();
        let out = k.touch(TouchAction::Down, 1, x, y, 1000, &mut fx);
        assert!(out.start_tick);

        fx.clear();
        assert!(k.tick(1100, &mut fx), "ждём дальше");
        assert!(fx.is_empty());

        assert!(!k.tick(1000 + LONG_PRESS_MS, &mut fx), "таймер больше не нужен");
        assert!(fx.contains(&commit("ё")));

        fx.clear();
        k.touch(TouchAction::Up, 1, x, y, 1500, &mut fx);
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_))), "«е» не добавляется");
    }

    #[test]
    fn long_press_soft_sign_with_shift_types_capital_hard_sign() {
        let mut k = kb_lang(Lang::Ru);
        tap(&mut k, "⇧");
        let (x, y) = center(&k, "ь");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.tick(LONG_PRESS_MS, &mut fx);
        assert!(fx.contains(&commit("Ъ")));
        // Shift был однократным — сброшен.
        assert!(tap(&mut k, "а").contains(&commit("а")));
    }

    #[test]
    fn moving_off_key_cancels_long_press() {
        let mut k = kb_lang(Lang::Ru);
        let (x, y) = center(&k, "е");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Move, 1, x, y + 200.0, 50, &mut fx);
        assert!(!k.tick(LONG_PRESS_MS + 10, &mut fx));
        assert!(!fx.contains(&commit("ё")));
    }

    #[test]
    fn style_button_in_the_ai_row_cycles() {
        let mut k = kb_lang(Lang::Ru);
        k.set_extra_row(true);
        for style in [1, 3, 2, 1] {
            assert!(tap_kind(&mut k, KeyKind::AiStyle).contains(&Effect::AiStyle(style)));
        }
    }

    #[test]
    fn style_button_stands_above_the_last_letter_of_the_top_row() {
        let mut k = kb_lang(Lang::Ru);
        k.set_extra_row(true);
        let style = rect_of(&k, KeyKind::AiStyle);
        let (x, _) = center(&k, "х");
        assert!(style.left <= x && x <= style.right, "«Стиль» над «х»");
        assert!(style.bottom <= k.rects.iter().find(|r| r.key.label == "х").unwrap().rect.top);
        // «≡» и переключение модели в ряд ИИ-кнопок больше не попадают.
        assert!(k.rects.iter().all(|r| !matches!(r.key.kind, KeyKind::MenuDrop | KeyKind::ModelNext)));
    }

    #[test]
    fn extra_row_adds_eleven_keys_with_ai_first() {
        let mut k = kb_lang(Lang::Ru);
        let low = k.height_px();
        assert!(k.set_extra_row(true));
        assert!(k.height_px() > low);
        assert_eq!(layout::extra_row().len(), 11);
        assert!(tap_kind(&mut k, KeyKind::AiOpen).contains(&Effect::OpenAi));
        assert!(tap_kind(&mut k, KeyKind::AiRewrite).contains(&Effect::AiRewrite));
        assert!(tap_kind(&mut k, KeyKind::AiTask).contains(&Effect::AiTask));
        assert!(tap_kind(&mut k, KeyKind::AiContinue).contains(&Effect::AiContinue));
        assert!(tap_kind(&mut k, KeyKind::AiFix).contains(&Effect::AiFix));
        assert!(tap_kind(&mut k, KeyKind::AiEmoji).contains(&Effect::AiEmoji));
    }

    #[test]
    fn long_press_on_dot_and_comma_no_longer_calls_ai() {
        let mut k = kb_lang(Lang::Ru);
        for label in [".", ","] {
            let (x, y) = center(&k, label);
            let mut fx = Vec::new();
            k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
            k.tick(LONG_PRESS_MS, &mut fx);
            k.touch(TouchAction::Up, 1, x, y, LONG_PRESS_MS + 20, &mut fx);
            assert!(fx.contains(&commit(label)));
            assert!(!fx.contains(&Effect::AiFix) && !fx.contains(&Effect::AiContinue));
        }
    }

    #[test]
    fn menu_has_ai_button() {
        let mut k = kb();
        open_menu(&mut k);
        assert!(tap_kind(&mut k, KeyKind::AiOpen).contains(&Effect::OpenAi));
    }

    #[test]
    fn hint_shows_alt_char() {
        let mut k = kb_lang(Lang::Ru);
        let hint_of = |k: &Keyboard, label: &str| {
            let kr = k.rects.iter().find(|r| r.key.label == label).unwrap();
            k.hint_for(&kr.key)
        };
        assert_eq!(hint_of(&k, "е"), "ё");
        assert_eq!(hint_of(&k, "а"), "");
        tap(&mut k, "⇧");
        assert_eq!(hint_of(&k, "ь"), "Ъ");
    }

    // ------------------------------------------------------------ свайп (glide-ввод)

    fn dict_of(words: &[(&str, u32)]) -> Dictionary {
        let text: String = words.iter().map(|(w, f)| format!("{}\t{}\n", w, f)).collect();
        Dictionary::parse(&text)
    }

    fn only_commits(fx: &[Effect]) -> Vec<Effect> {
        fx.iter()
            .filter(|e| matches!(e, Effect::Commit(_) | Effect::CommitSpaced { .. } | Effect::CommitGlide(_)))
            .cloned()
            .collect()
    }

    fn swiped(text: &str) -> Effect {
        Effect::CommitGlide(text.to_string())
    }

    fn spaced(after: &str, text: &str) -> Effect {
        Effect::CommitSpaced {
            after: after.to_string(),
            text: text.to_string(),
        }
    }

    const HELLO: [&str; 5] = ["h", "e", "l", "l", "o"];

    #[test]
    fn space_appears_before_the_next_glide() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        glide(&mut k, &HELLO);
        let fx = glide(&mut k, &HELLO);
        assert_eq!(only_commits(&fx), vec![spaced("hello", "hello")]);
    }

    #[test]
    fn space_appears_before_the_next_typed_letter_only_once() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        glide(&mut k, &HELLO);
        assert!(tap(&mut k, "q").contains(&spaced("hello", "q")));
        assert!(tap(&mut k, "w").contains(&commit("w")));
    }

    #[test]
    fn punctuation_sticks_to_the_glided_word() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        glide(&mut k, &HELLO);
        assert!(tap(&mut k, ",").contains(&commit(",")));
        let fx = glide(&mut k, &HELLO);
        assert_eq!(only_commits(&fx), vec![spaced("hello,", "hello")]);
    }

    #[test]
    fn punctuation_from_symbols_layout_sticks_too() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        glide(&mut k, &HELLO);
        tap(&mut k, "?123");
        assert!(tap(&mut k, "?").contains(&commit("?")));
        tap(&mut k, "ABC");
        let fx = glide(&mut k, &HELLO);
        assert_eq!(only_commits(&fx), vec![spaced("hello?", "hello")]);
    }

    #[test]
    fn space_key_and_backspace_drop_the_pending_space() {
        for key in [" ", "⌫", "⏎"] {
            let mut k = kb_with_dict(Lang::En, &EN_WORDS);
            glide(&mut k, &HELLO);
            tap(&mut k, key);
            assert!(tap(&mut k, "q").contains(&commit("q")), "клавиша {:?}", key);
        }
    }

    /// Палец идёт по центрам клавиш `labels`, события через каждые ~8 px.
    fn glide_moves(k: &mut Keyboard, id: i32, labels: &[&str], t0: i64, fx: &mut Vec<Effect>) -> i64 {
        let pts: Vec<(f32, f32)> = labels.iter().map(|l| center(k, l)).collect();
        let mut t = t0;
        for w in pts.windows(2) {
            let seg = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
            let n = ((seg / 8.0) as usize).max(1);
            for i in 1..=n {
                let f = i as f32 / n as f32;
                let x = w[0].0 + (w[1].0 - w[0].0) * f;
                let y = w[0].1 + (w[1].1 - w[0].1) * f;
                k.touch(TouchAction::Move, id, x, y, t, fx);
                t += 5;
            }
        }
        t
    }

    /// Целый свайп: касание первой клавиши, движение по остальным, отпускание на последней.
    fn glide(k: &mut Keyboard, labels: &[&str]) -> Vec<Effect> {
        let mut fx = Vec::new();
        let first = center(k, labels[0]);
        let last = center(k, labels[labels.len() - 1]);
        k.touch(TouchAction::Down, 1, first.0, first.1, 0, &mut fx);
        let t = glide_moves(k, 1, labels, 1, &mut fx);
        k.touch(TouchAction::Up, 1, last.0, last.1, t, &mut fx);
        fx
    }

    fn kb_with_dict(lang: Lang, words: &[(&str, u32)]) -> Keyboard {
        let mut k = kb_lang(lang);
        k.test_dict = Some(dict_of(words));
        k
    }

    const EN_WORDS: [(&str, u32); 5] = [
        ("hello", 1000),
        ("help", 1000),
        ("hell", 1000),
        ("halo", 500),
        ("jello", 100),
    ];

    #[test]
    fn glide_types_best_word_without_trailing_space() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        let fx = glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert_eq!(only_commits(&fx), vec![swiped("hello")], "ни одной отдельной буквы");
    }

    #[test]
    fn backspace_after_glide_deletes_word_once() {
        let mut k = kb();
        k.test_dict = Some(dict_of(&[("hello", 100)]));
        glide(&mut k, &["h", "e", "l", "o"]);
        let fx = tap(&mut k, "⌫");
        assert!(fx.contains(&Effect::DeleteWord {
            word: "hello".to_string(),
            after: String::new(),
        }));
        assert!(!fx.contains(&Effect::SendKey(KEYCODE_DEL)));
        assert!(tap(&mut k, "⌫").contains(&Effect::SendKey(KEYCODE_DEL)));
    }

    #[test]
    fn backspace_after_second_glide_restores_pending_space() {
        let mut k = kb();
        k.test_dict = Some(dict_of(&[("hello", 100)]));
        glide(&mut k, &["h", "e", "l", "o"]);
        glide(&mut k, &["h", "e", "l", "o"]);
        assert!(tap(&mut k, "⌫").contains(&Effect::DeleteWord {
            word: "hello".to_string(),
            after: "hello".to_string(),
        }));
        assert!(glide(&mut k, &["h", "e", "l", "o"]).contains(&Effect::CommitSpaced {
            after: "hello".to_string(),
            text: "hello".to_string(),
        }));
    }

    #[test]
    fn backspace_after_typing_deletes_one_char() {
        let mut k = kb();
        k.test_dict = Some(dict_of(&[("hello", 100)]));
        glide(&mut k, &["h", "e", "l", "o"]);
        tap(&mut k, ".");
        let fx = tap(&mut k, "⌫");
        assert!(fx.contains(&Effect::SendKey(KEYCODE_DEL)));
        assert!(!fx.iter().any(|e| matches!(e, Effect::DeleteWord { .. })));
    }

    #[test]
    fn glide_after_typed_word_asks_for_space() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        tap(&mut k, "q");
        let fx = glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert_eq!(only_commits(&fx), vec![swiped("hello")]);
    }

    #[test]
    fn glide_without_auto_space_types_word_only() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        k.set_auto_space(false);
        let fx = glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert_eq!(only_commits(&fx), vec![commit("hello")], "пробела после слова нет");
    }

    #[test]
    fn auto_space_off_does_not_affect_space_key() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        k.set_auto_space(false);
        assert!(tap(&mut k, " ").contains(&commit(" ")));
    }

    #[test]
    fn trail_follows_finger_only_during_glide() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        assert!(k.frame().trail.is_empty());
        let (hx, hy) = center(&k, "h");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, hx, hy, 0, &mut fx);
        assert!(k.frame().trail.is_empty(), "палец ещё на первой букве — это не свайп");
        let t = glide_moves(&mut k, 1, &["h", "e", "l"], 1, &mut fx);
        let trail = k.frame().trail;
        assert!(trail.len() >= 3, "линия копится за пальцем");
        assert_eq!(trail[0], (hx, hy), "линия начинается в точке касания");
        let (lx, ly) = center(&k, "l");
        let out = k.touch(TouchAction::Move, 1, lx + 1.0, ly, t, &mut fx);
        assert!(out.invalidate, "каждое движение свайпа перерисовывает клавиатуру");
        k.touch(TouchAction::Up, 1, lx, ly, t + 5, &mut fx);
        assert!(k.frame().trail.is_empty(), "после отпускания линия исчезает");
    }

    #[test]
    fn trail_disappears_on_cancel() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        let (x, y) = center(&k, "h");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        glide_moves(&mut k, 1, &["h", "e", "l"], 1, &mut fx);
        assert!(!k.frame().trail.is_empty());
        k.touch(TouchAction::Cancel, 1, x, y, 100, &mut fx);
        assert!(k.frame().trail.is_empty());
    }

    // ------------------------------------------------------------ личный словарь

    fn type_word(k: &mut Keyboard, letters: &str) -> Vec<Effect> {
        let mut fx = Vec::new();
        for c in letters.chars() {
            fx.extend(tap(k, &c.to_string()));
        }
        fx
    }

    fn learn(word: &str) -> Effect {
        Effect::LearnWord(word.to_string(), Lang::En.code())
    }

    #[test]
    fn typed_word_is_learned_on_space() {
        let mut k = kb();
        let fx = type_word(&mut k, "hello");
        assert!(!fx.contains(&learn("hello")), "пока слово не закончено, не запоминаем");
        assert!(tap(&mut k, " ").contains(&learn("hello")));
    }

    #[test]
    fn typed_word_is_learned_on_comma_and_enter() {
        let mut k = kb();
        type_word(&mut k, "hello");
        assert!(tap(&mut k, ",").contains(&learn("hello")));
        type_word(&mut k, "world");
        assert!(tap(&mut k, "⏎").contains(&learn("world")));
    }

    #[test]
    fn typed_word_is_lowercased() {
        let mut k = kb();
        tap(&mut k, "⇧");
        type_word(&mut k, "hello");
        assert!(tap(&mut k, " ").contains(&learn("hello")));
    }

    #[test]
    fn short_words_are_not_learned() {
        let mut k = kb();
        type_word(&mut k, "ok");
        assert!(!tap(&mut k, " ").iter().any(|e| matches!(e, Effect::LearnWord(..))));
    }

    #[test]
    fn backspace_edits_the_word_being_typed() {
        let mut k = kb();
        type_word(&mut k, "hellx");
        tap(&mut k, "⌫");
        type_word(&mut k, "o");
        assert!(tap(&mut k, " ").contains(&learn("hello")));
    }

    #[test]
    fn learning_can_be_turned_off() {
        let mut k = kb();
        k.set_learning(false);
        type_word(&mut k, "hello");
        assert!(!tap(&mut k, " ").iter().any(|e| matches!(e, Effect::LearnWord(..))));
    }

    #[test]
    fn field_may_forbid_learning() {
        let mut k = kb();
        k.reset(IME_FLAG_NO_PERSONALIZED_LEARNING);
        type_word(&mut k, "hello");
        assert!(!tap(&mut k, " ").iter().any(|e| matches!(e, Effect::LearnWord(..))));
    }

    #[test]
    fn glide_drops_the_half_typed_word() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        type_word(&mut k, "he");
        glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert!(!tap(&mut k, " ").iter().any(|e| matches!(e, Effect::LearnWord(..))));
    }

    #[test]
    fn symbols_layout_does_not_learn_digits() {
        let mut k = kb();
        tap(&mut k, "?123");
        type_word(&mut k, "123");
        assert!(!tap(&mut k, " ").iter().any(|e| matches!(e, Effect::LearnWord(..))));
    }

    #[test]
    fn glide_prefers_user_word_between_identical_paths() {
        let mut k = kb_with_dict(Lang::En, &[("hell", 1000), ("hel", 900)]);
        let fx = glide(&mut k, &["h", "e", "l"]);
        assert_eq!(only_commits(&fx), vec![swiped("hell")]);
        k.test_user = Some(dict_of(&[("hel", 5)]));
        let fx = glide(&mut k, &["h", "e", "l"]);
        assert_eq!(only_commits(&fx), vec![spaced("hell", "hel")]);
    }

    #[test]
    fn glide_uses_user_word_without_main_dictionary_word() {
        let mut k = kb_with_dict(Lang::En, &[]);
        k.test_user = Some(dict_of(&[("hello", 1)]));
        let fx = glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert_eq!(only_commits(&fx), vec![swiped("hello")]);
    }

    #[test]
    fn glide_in_russian() {
        let mut k = kb_with_dict(
            Lang::Ru,
            &[("привет", 1000), ("приказ", 500), ("пока", 2000), ("прогон", 100)],
        );
        let fx = glide(&mut k, &["п", "р", "и", "в", "е", "т"]);
        assert_eq!(only_commits(&fx), vec![swiped("привет")]);
    }

    #[test]
    fn glide_with_shift_once_capitalizes_and_resets_shift() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        tap(&mut k, "⇧");
        let fx = glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert_eq!(only_commits(&fx), vec![swiped("Hello")]);
        assert!(tap(&mut k, "q").contains(&commit("q")), "Shift сброшен");
    }

    #[test]
    fn glide_with_caps_uppercases_word() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        tap(&mut k, "⇧");
        tap(&mut k, "⇧");
        let fx = glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert_eq!(only_commits(&fx), vec![swiped("HELLO")]);
        assert!(tap(&mut k, "q").contains(&commit("Q")), "Caps остался");
    }

    #[test]
    fn glide_without_dictionary_types_nothing() {
        // Английского словаря в общем хранилище в тестах нет.
        let mut k = kb_lang(Lang::En);
        let fx = glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert!(only_commits(&fx).is_empty());
    }

    #[test]
    fn glide_without_matching_word_types_nothing() {
        let mut k = kb_with_dict(Lang::En, &[("quiz", 1000), ("zap", 1000)]);
        let fx = glide(&mut k, &["h", "e", "l", "l", "o"]);
        assert!(only_commits(&fx).is_empty());
    }

    #[test]
    fn tap_with_tiny_wiggle_still_types_letter() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        let (x, y) = center(&k, "h");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Move, 1, x + 4.0, y + 2.0, 5, &mut fx);
        k.touch(TouchAction::Up, 1, x + 4.0, y + 2.0, 10, &mut fx);
        assert_eq!(only_commits(&fx), vec![commit("h")]);
    }

    #[test]
    fn tap_slipping_over_the_key_edge_still_types_letter() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        let (x, y) = center(&k, "h");
        let idx = k.key_at(x, y).unwrap();
        let edge = k.rects[idx].hit.right;
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, edge - 2.0, y, 0, &mut fx);
        k.touch(TouchAction::Move, 1, edge + 2.0, y, 5, &mut fx);
        k.touch(TouchAction::Up, 1, edge + 2.0, y, 10, &mut fx);
        assert_eq!(only_commits(&fx), vec![commit("h")]);
    }

    #[test]
    fn field_word_restores_the_lost_beginning() {
        let ru = |typed, field| field_word(Lang::Ru, typed, field);
        assert_eq!(ru("еправильно", "Неправильно"), Some("неправильно".to_string()));
        assert_eq!(ru("ланшет", "планшет"), Some("планшет".to_string()));
        assert_eq!(ru("елка", "Ёлка"), Some("елка".to_string()));
        assert_eq!(ru("мартфон", ""), None, "поле не подтверждает слово");
        assert_eq!(ru("привет", "мир"), None);
        assert_eq!(ru("фон", "smartфон"), None, "смесь алфавитов");
    }

    #[test]
    fn glide_is_not_a_tap_on_the_first_letter() {
        let mut k = kb_with_dict(Lang::En, &[("it", 1000)]);
        let fx = glide(&mut k, &["i", "t"]);
        assert_eq!(only_commits(&fx), vec![swiped("it")], "ни «i», ни «t» отдельно");
    }

    #[test]
    fn glide_on_symbols_layout_does_nothing() {
        let mut k = kb_with_dict(Lang::En, &[("it", 1000)]);
        tap(&mut k, "?123");
        let fx = glide(&mut k, &["1", "2", "3"]);
        assert!(only_commits(&fx).is_empty());
    }

    #[test]
    fn glide_does_not_start_on_punctuation_or_space() {
        let mut k = kb_with_dict(Lang::En, &[("nm", 1000), ("mn", 1000)]);
        let fx = glide(&mut k, &[",", "m", "n"]);
        assert!(only_commits(&fx).is_empty());
        let fx = glide(&mut k, &[".", "n", "m"]);
        assert!(only_commits(&fx).is_empty());
    }

    #[test]
    fn cancel_drops_glide() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        let (x, y) = center(&k, "h");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        let t = glide_moves(&mut k, 1, &["h", "e", "l", "l", "o"], 1, &mut fx);
        k.touch(TouchAction::Cancel, 1, x, y, t, &mut fx);
        k.touch(TouchAction::Up, 1, x, y, t + 5, &mut fx);
        assert!(only_commits(&fx).is_empty());
    }

    #[test]
    fn second_finger_can_type_during_glide() {
        let mut k = kb_with_dict(Lang::En, &EN_WORDS);
        let mut fx = Vec::new();
        let (hx, hy) = center(&k, "h");
        let (ax, ay) = center(&k, "a");
        let (ox, oy) = center(&k, "o");
        k.touch(TouchAction::Down, 1, hx, hy, 0, &mut fx);
        let t = glide_moves(&mut k, 1, &["h", "e"], 1, &mut fx);
        k.touch(TouchAction::Down, 2, ax, ay, t, &mut fx);
        k.touch(TouchAction::Up, 2, ax, ay, t + 5, &mut fx);
        let t = glide_moves(&mut k, 1, &["e", "l", "l", "o"], t + 10, &mut fx);
        k.touch(TouchAction::Up, 1, ox, oy, t, &mut fx);
        assert_eq!(only_commits(&fx), vec![commit("a"), swiped("hello")]);
    }

    #[test]
    fn long_press_is_not_glide() {
        let mut k = kb_with_dict(Lang::Ru, &[("еж", 1000)]);
        let (x, y) = center(&k, "е");
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.tick(LONG_PRESS_MS, &mut fx);
        assert!(fx.contains(&commit("ё")));
        let (jx, jy) = center(&k, "ж");
        k.touch(TouchAction::Move, 1, jx, jy, LONG_PRESS_MS + 10, &mut fx);
        k.touch(TouchAction::Up, 1, jx, jy, LONG_PRESS_MS + 20, &mut fx);
        assert_eq!(only_commits(&fx), vec![commit("ё")], "после долгого нажатия слова нет");
    }

    #[test]
    fn glide_geometry_has_letters_and_alts() {
        let k = kb_lang(Lang::Ru);
        let geo = k.glide_geometry().expect("геометрия");
        assert!(geo.unit() > 0.0);
        assert_eq!(geo.center('ё'), geo.center('е'));
        assert!(geo.center('й').is_some());
        assert!(geo.center(',').is_none(), "запятая — не буква");
        let mut k = kb_lang(Lang::En);
        tap(&mut k, "?123");
        assert!(k.glide_geometry().is_none(), "на символах свайпа нет");
    }
    // ------------------------------------------------ меню настроек и плавающий режим

    fn tap_toggle(k: &mut Keyboard) -> Vec<Effect> {
        // У кнопки нет подписи в раскладке: ищем её по виду клавиши.
        let (x, y) = {
            let kr = k
                .rects
                .iter()
                .find(|r| r.key.kind == KeyKind::FloatToggle)
                .expect("кнопки плавающего режима нет");
            (kr.hit.center_x(), kr.hit.center_y())
        };
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Up, 1, x, y, 10, &mut fx);
        fx
    }

    #[test]
    fn settings_button_opens_menu_and_back_returns_to_symbols() {
        let mut k = kb();
        tap(&mut k, "?123");
        assert!(!k.menu_open());
        let fx = enter_menu(&mut k);
        assert!(k.menu_open());
        // Сама кнопка ничего не вводит.
        assert!(!fx.iter().any(|e| matches!(
            e,
            Effect::Commit(_) | Effect::CommitSpaced { .. } | Effect::CommitGlide(_) | Effect::SendKey(_)
        )));
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::FloatToggle));
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::Char));

        tap(&mut k, "←");
        assert!(!k.menu_open());
        assert!(k.rects.iter().any(|r| r.key.label == "1"));
    }

    #[test]
    fn settings_gear_is_gone_from_symbols_layout() {
        let mut k = kb();
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::Settings));
        tap(&mut k, "?123");
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::Settings));
        // На её месте пустая кнопка-заглушка.
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::Stub));
    }

    #[test]
    fn float_toggle_switches_mode_and_reports_it() {
        let mut k = kb();
        tap(&mut k, "?123");
        enter_menu(&mut k);
        assert!(!k.floating());

        let fx = tap_toggle(&mut k);
        assert!(k.floating());
        assert!(fx.contains(&Effect::FloatingChanged(true)));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_))));

        let fx = tap_toggle(&mut k);
        assert!(!k.floating());
        assert!(fx.contains(&Effect::FloatingChanged(false)));
    }

    #[test]
    fn float_toggle_is_a_menu_button_with_one_icon_and_state_shown_by_highlight() {
        let mut k = kb();
        tap(&mut k, "?123");
        enter_menu(&mut k);
        let docked_rect = rect_of(&k, KeyKind::FloatToggle);
        // Кнопка меню: ниже ряда и не уже своей высоты.
        assert!(docked_rect.bottom - docked_rect.top < k.row_height());
        assert!(docked_rect.right - docked_rect.left >= docked_rect.bottom - docked_rect.top);

        // Ни текста рядом, ни «Вкл» / «Выкл»: состояние видно по цвету кнопки (значок один).
        let labels: Vec<String> = k.frame().keys.iter().map(|d| d.label.clone()).collect();
        for text in ["Выкл", "Вкл", "Плавающий режим"] {
            assert!(!labels.contains(&text.to_string()), "лишняя подпись: {text}");
        }
        let docked = k.frame();
        let docked_color = docked.keys[k
            .rects
            .iter()
            .position(|r| r.key.kind == KeyKind::FloatToggle)
            .unwrap()]
        .color;
        assert_ne!(docked_color, COLOR_KEY_ACCENT, "не выбрана — обычная кнопка");

        tap_toggle(&mut k);
        let floating = k.frame();
        let floating_rect = rect_of(&k, KeyKind::FloatToggle);
        let idx = k
            .rects
            .iter()
            .position(|r| r.key.kind == KeyKind::FloatToggle)
            .unwrap();
        assert_eq!(floating.keys[idx].color, COLOR_KEY_ACCENT, "выбрана — подсвечена");
        // Значок на кнопке есть в обоих состояниях; включённая кнопка подсвечена, значок на ней
        // белый. Кнопка при смене режима переезжает вместе с панелью, поэтому значок ищем у её
        // места в своём кадре.
        let icon_of = |f: &Frame, r: Rect| {
            let c = (r.center_x(), r.center_y());
            f.icons
                .iter()
                .find(|i| {
                    (i.left + i.width as f32 / 2.0 - c.0).abs() < 1.0
                        && (i.top + i.height as f32 / 2.0 - c.1).abs() < 1.0
                })
                .map(|i| i.pixels.clone())
                .expect("значок кнопки плавающего режима")
        };
        assert!(!icon_of(&docked, docked_rect).is_empty());
        let lit = icon_of(&floating, floating_rect);
        assert!(lit.iter().any(|p| ((*p as u32) >> 24) == 255));
        for p in lit.iter().filter(|p| ((**p as u32) >> 24) == 255) {
            assert_eq!((*p as u32) & 0x00FF_FFFF, COLOR_TEXT & 0x00FF_FFFF, "на подсветке значок белый");
        }
    }

    fn tap_kind(k: &mut Keyboard, kind: KeyKind) -> Vec<Effect> {
        let (x, y) = {
            let kr = k
                .rects
                .iter()
                .find(|r| r.key.kind == kind)
                .expect("такой кнопки нет");
            (kr.hit.center_x(), kr.hit.center_y())
        };
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Up, 1, x, y, 10, &mut fx);
        fx
    }

    /// Шестерёнки на раскладке знаков больше нет: меню настроек открываем напрямую.
    fn enter_menu(k: &mut Keyboard) -> Vec<Effect> {
        k.menu = true;
        k.palette = false;
        k.rebuild_rects();
        Vec::new()
    }

    fn open_menu(k: &mut Keyboard) {
        tap(k, "?123");
        enter_menu(k);
        assert!(k.menu_open());
    }

    fn rect_of(k: &Keyboard, kind: KeyKind) -> Rect {
        k.rects.iter().find(|r| r.key.kind == kind).unwrap().rect
    }

    #[test]
    fn menu_has_settings_and_color_buttons_in_the_toggle_style() {
        let mut k = kb();
        open_menu(&mut k);
        let toggle = rect_of(&k, KeyKind::FloatToggle);
        let settings = rect_of(&k, KeyKind::SettingsOpen);
        let color = rect_of(&k, KeyKind::ColorOpen);
        for r in [settings, color] {
            // Тот же размер и тот же ряд; слева направо: цвет, режим, настройки.
            assert!((r.right - r.left - (toggle.right - toggle.left)).abs() < 1e-3);
            assert!((r.bottom - r.top - (toggle.bottom - toggle.top)).abs() < 1e-3);
            assert!((r.top - toggle.top).abs() < 1e-3);
        }
        assert!(color.right < toggle.left && toggle.right < settings.left);

        // Подписей рядом с кнопками нет: клавиши кадра — это только сами кнопки.
        let f = k.frame();
        assert_eq!(f.keys.len(), k.rects.len());
        let labels: Vec<String> = f.keys.iter().map(|d| d.label.clone()).collect();
        for text in ["Настройки клавиатуры", "Цвет клавиатуры", "Плавающий режим", "Размер клавиатуры"] {
            assert!(!labels.contains(&text.to_string()), "лишняя подпись: {text}");
        }
        // Палитра, шестерёнка, плавающий режим, обновление и слова — значки, а не подписи-эмодзи.
        assert!(!labels.contains(&"🎨".to_string()) && !labels.contains(&"📖".to_string()));
        assert_eq!(f.icons.len(), 5);
        for i in &f.icons {
            assert!(i.width > 0 && i.pixels.len() == i.width * i.height);
        }
    }

    #[test]
    fn symbols_layout_has_no_icons_and_letters_have_no_icons_without_extra_row() {
        let mut k = kb();
        tap(&mut k, "?123");
        assert!(k.frame().icons.is_empty(), "шестерёнки на знаках больше нет");
        tap(&mut k, "ABC");
        assert!(k.frame().icons.is_empty());
    }

    #[test]
    fn menu_stays_open_after_toggling_floating_mode_and_restart() {
        let mut k = kb();
        open_menu(&mut k);
        tap_toggle(&mut k);
        assert!(k.floating() && k.menu_open());
        // Приложение подстроилось под новую высоту окна и заново запустило ввод в том же поле.
        k.restart(0);
        assert!(k.menu_open() && k.floating());
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::FloatToggle));
        // Откатить режим можно той же кнопкой, не заходя в меню заново.
        tap_toggle(&mut k);
        assert!(!k.floating() && k.menu_open());
        k.restart(0);
        assert!(k.menu_open());
        // «←» возвращает на раскладку знаков, как и раньше.
        tap(&mut k, "←");
        assert!(!k.menu_open());
        assert!(k.rects.iter().any(|r| r.key.label == "1"));
    }

    #[test]
    fn restart_keeps_open_palette_but_plain_restart_changes_nothing_else() {
        let mut k = kb();
        open_menu(&mut k);
        tap_kind(&mut k, KeyKind::ColorOpen);
        k.restart(0);
        assert!(k.menu_open() && k.frame().picker.is_some());
        // Без меню restart — обычный сброс.
        let mut k = kb();
        tap(&mut k, "?123");
        k.restart(0);
        assert!(k.rects.iter().any(|r| r.key.label == "q"));
    }

    #[test]
    fn update_button_is_an_icon_at_the_end_of_the_settings_row_and_asks_for_a_check() {
        let mut k = kb();
        open_menu(&mut k);
        let toggle = rect_of(&k, KeyKind::FloatToggle);
        let back = rect_of(&k, KeyKind::MenuBack);
        let settings = rect_of(&k, KeyKind::SettingsOpen);
        let update = rect_of(&k, KeyKind::UpdateOpen);
        assert!((update.right - update.left - (toggle.right - toggle.left)).abs() < 1e-3);
        assert!((update.bottom - update.top - (toggle.bottom - toggle.top)).abs() < 1e-3);
        // Ряд настройки — прямо над рядом с «←», кнопка последняя в нём.
        assert!(update.left > settings.right && (update.top - toggle.top).abs() < 1e-3);
        assert!(update.bottom <= back.top + 1e-3);
        // Без подписи: значок (палитра, плавающий режим, шестерёнка, загрузка и слова — пять значков).
        let f = k.frame();
        assert_eq!(f.icons.len(), 5);
        assert!(f.keys.iter().all(|d| d.label != "Проверить обновления"));

        let fx = tap_kind(&mut k, KeyKind::UpdateOpen);
        assert!(fx.contains(&Effect::CheckUpdate));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));
        assert!(k.menu_open(), "меню остаётся открытым");

        // В плавающем режиме «↕» нет, а кнопки остаются в тех же колонках.
        let mut f = kb_floating();
        tap(&mut f, "?123");
        enter_menu(&mut f);
        let panel = f.panel_rect().expect("панель");
        let update = rect_of(&f, KeyKind::UpdateOpen);
        let settings = rect_of(&f, KeyKind::SettingsOpen);
        assert!(f.rects.iter().all(|r| r.key.kind != KeyKind::ResizeOpen));
        assert!(update.left > settings.right && update.right <= panel.right);
    }

    #[test]
    fn words_button_comes_after_templates_and_asks_to_open_the_words_screen() {
        let mut k = kb();
        open_menu(&mut k);
        let toggle = rect_of(&k, KeyKind::FloatToggle);
        let templates = rect_of(&k, KeyKind::TemplateOpen);
        let words = rect_of(&k, KeyKind::WordsOpen);
        assert!((words.right - words.left - (toggle.right - toggle.left)).abs() < 1e-3);
        assert!(words.left > templates.right && (words.top - templates.top).abs() < 1e-3);
        assert!(words.right <= k.width, "кнопка помещается в ширину клавиатуры");

        let fx = tap_kind(&mut k, KeyKind::WordsOpen);
        assert!(fx.contains(&Effect::OpenWords));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));
        assert!(k.menu_open() && !k.clip_open(), "меню остаётся открытым, панелей нет");

        // В плавающем режиме кнопка тоже есть и тоже помещается в панель.
        let mut f = kb_floating();
        tap(&mut f, "?123");
        enter_menu(&mut f);
        let templates = rect_of(&f, KeyKind::TemplateOpen);
        let words = rect_of(&f, KeyKind::WordsOpen);
        let panel = f.panel_rect().expect("панель");
        assert!(words.left > templates.right && words.right <= panel.right);
    }

    /// Все кнопки главного меню (без «←»).
    fn menu_buttons(k: &Keyboard) -> Vec<&KeyRect> {
        k.rects
            .iter()
            .filter(|r| r.key.kind != KeyKind::MenuBack)
            .collect()
    }

    #[test]
    fn menu_buttons_are_one_size_wider_than_tall_and_do_not_overlap() {
        for mut k in [kb(), kb_floating()] {
            tap(&mut k, "?123");
            enter_menu(&mut k);
            let back = rect_of(&k, KeyKind::MenuBack);
            let panel = k.panel_rect();
            let right_edge = panel.map_or(k.width, |p| p.right);
            let first = menu_buttons(&k)[0].rect;
            let (w, h) = (first.right - first.left, first.bottom - first.top);
            assert!(w > h, "кнопка шире, чем выше: {w} × {h}");
            assert!(h < k.row_height() && h > k.row_height() - 2.0 * k.gap());
            let all = menu_buttons(&k);
            for (i, a) in all.iter().enumerate() {
                assert!((a.rect.right - a.rect.left - w).abs() < 1e-3);
                assert!((a.rect.bottom - a.rect.top - h).abs() < 1e-3);
                assert!(a.rect.left >= back.right && a.rect.right <= right_edge);
                for b in &all[i + 1..] {
                    let apart = a.hit.right <= b.hit.left + 1e-3
                        || b.hit.right <= a.hit.left + 1e-3
                        || a.hit.bottom <= b.hit.top + 1e-3
                        || b.hit.bottom <= a.hit.top + 1e-3;
                    assert!(apart, "области касания пересекаются: {:?} и {:?}", a.key.kind, b.key.kind);
                }
            }
        }
    }

    #[test]
    fn menu_puts_daily_tools_in_the_bottom_row_and_setup_right_above_it() {
        let mut k = kb();
        open_menu(&mut k);
        let back = rect_of(&k, KeyKind::MenuBack);
        let tops = |kinds: &[KeyKind]| -> Vec<f32> {
            kinds.iter().map(|&kind| rect_of(&k, kind).top).collect()
        };
        // Нижний ряд — на одной линии с «←», слева направо: ИИ, буфер, шаблоны, слова.
        let tools = [KeyKind::AiOpen, KeyKind::ClipOpen, KeyKind::TemplateOpen, KeyKind::WordsOpen];
        for t in tops(&tools) {
            assert!((t - back.top).abs() < 3.0);
        }
        for pair in tools.windows(2) {
            assert!(rect_of(&k, pair[0]).right < rect_of(&k, pair[1]).left);
        }
        // Ряд настройки — ровно над ним, одна линия.
        let setup = [
            KeyKind::ColorOpen,
            KeyKind::FloatToggle,
            KeyKind::ResizeOpen,
            KeyKind::SettingsOpen,
            KeyKind::UpdateOpen,
        ];
        let row = tops(&setup);
        for t in &row {
            assert!((t - row[0]).abs() < 1e-3);
        }
        assert!(row[0] < back.top && back.top - row[0] < 2.0 * k.row_height());
        for pair in setup.windows(2) {
            assert!(rect_of(&k, pair[0]).right < rect_of(&k, pair[1]).left);
        }
        // Колонки общие: кисточка над «AI», «⚙» над «📖»... кнопки с одинаковым номером колонки совпадают.
        let ai = rect_of(&k, KeyKind::AiOpen);
        let color = rect_of(&k, KeyKind::ColorOpen);
        assert!((ai.left - color.left).abs() < 1e-3);
        let words = rect_of(&k, KeyKind::WordsOpen);
        let settings = rect_of(&k, KeyKind::SettingsOpen);
        assert!((words.left - settings.left).abs() < 1e-3);
    }

    #[test]
    fn menu_columns_stay_put_when_floating_mode_hides_resize() {
        // Колонка кнопки — по центру её области касания: она не зависит от того, упёрлась ли
        // кнопка в предел ширины.
        let column = |k: &Keyboard, left: f32, width: f32| {
            let hit = k.rects.iter().find(|r| r.key.kind == KeyKind::SettingsOpen).unwrap().hit;
            ((hit.center_x() - left) / width * 10.0).round() / 10.0
        };
        let mut k = kb();
        open_menu(&mut k);
        let docked = column(&k, 0.0, k.width);
        let mut f = kb_floating();
        tap(&mut f, "?123");
        enter_menu(&mut f);
        let p = f.panel_rect().expect("панель");
        assert!((docked - column(&f, p.left, p.right - p.left)).abs() < 1e-3);
    }

    #[test]
    fn menu_with_ai_row_keeps_clip_and_templates_out_and_closes_the_gap() {
        let mut k = kb();
        k.set_extra_row(true);
        open_menu(&mut k);
        assert!(k.rects.iter().all(|r| !matches!(r.key.kind, KeyKind::ClipOpen | KeyKind::TemplateOpen)));
        // «AI» уже есть в ряду над буквами: в меню её нет, «📖» встаёт первой в нижнем ряду.
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::AiOpen || r.rect.top < back_top(&k)));
        let words = rect_of(&k, KeyKind::WordsOpen);
        let back = rect_of(&k, KeyKind::MenuBack);
        let color = rect_of(&k, KeyKind::ColorOpen);
        assert!((words.top - back.top).abs() < 3.0);
        assert!((words.left - color.left).abs() < 1e-3, "«📖» в первой колонке, под кисточкой");
    }

    fn back_top(k: &Keyboard) -> f32 {
        rect_of(k, KeyKind::MenuBack).top
    }

    #[test]
    fn settings_button_asks_to_open_app_settings_and_types_nothing() {
        let mut k = kb();
        open_menu(&mut k);
        let fx = tap_kind(&mut k, KeyKind::SettingsOpen);
        assert!(fx.contains(&Effect::OpenSettings));
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));
    }

    #[test]
    fn color_button_opens_palette_and_back_closes_it_step_by_step() {
        let mut k = kb();
        open_menu(&mut k);
        assert!(k.frame().picker.is_none());
        tap_kind(&mut k, KeyKind::ColorOpen);

        // Палитра на месте кнопок меню: остались только «↺» (без подписи) и «←».
        let picker = k.frame().picker.expect("палитра показана");
        assert!(picker.width > picker.height && picker.pixels.len() == picker.width * picker.height);
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::ColorReset));
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::FloatToggle));
        let labels: Vec<String> = k.frame().keys.iter().map(|d| d.label.clone()).collect();
        assert!(!labels.contains(&"Цвет клавиатуры".to_string()));
        assert!(!labels.contains(&"Стандартный цвет".to_string()));
        assert!(labels.contains(&"↺".to_string()));

        // Кнопки слева от палитры, «↺» над «←»; палитра не заходит на них.
        let reset = rect_of(&k, KeyKind::ColorReset);
        let back = rect_of(&k, KeyKind::MenuBack);
        assert!((reset.left - back.left).abs() < 1e-3 && (reset.right - back.right).abs() < 1e-3);
        assert!(reset.bottom <= back.top + 1e-3);
        assert!(picker.left >= reset.right && picker.left >= back.right);

        // «←» закрывает палитру, но не меню; второй раз — выход на раскладку знаков.
        tap(&mut k, "←");
        assert!(k.menu_open() && k.frame().picker.is_none());
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::FloatToggle));
        tap(&mut k, "←");
        assert!(!k.menu_open());
    }

    #[test]
    fn palette_takes_the_whole_keyboard_height_and_fits_the_width() {
        let mut k = kb();
        open_menu(&mut k);
        tap_kind(&mut k, KeyKind::ColorOpen);
        let rows_h = 4.0 * 52.0;
        let (left, top, h) = k.picker_box().unwrap();
        // Все четыре ряда, а не три: палитра заходит и на нижний ряд.
        assert!(h > 3.0 * 52.0 && h <= rows_h);
        assert!(top >= 4.0 && top + h <= 4.0 + rows_h);
        assert!(left + color::picker_width(h).floor() <= k.width);

        // Узкая панель: палитра уменьшается, но не выходит за край и не залезает на кнопки.
        let hh = k.height;
        k.resize(300.0, hh);
        let (left, _, h2) = k.picker_box().unwrap();
        assert!(h2 > 0.0 && h2 < h);
        let reset = rect_of(&k, KeyKind::ColorReset);
        assert!(left >= reset.right);
        assert!(left + color::picker_width(h2).floor() <= 300.0);
    }

    #[test]
    fn dragging_palette_recolors_keyboard_at_once_and_reports_on_release() {
        let mut k = kb();
        open_menu(&mut k);
        tap_kind(&mut k, KeyKind::ColorOpen);
        let (left, top, h) = k.picker_box().unwrap();
        // Точка круга правее центра.
        let (x, y) = (left + h * 0.28 + h * 0.5 + h * 0.2, top + h / 2.0);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        assert!(k.frame().bg != COLOR_BG, "цвет применился сразу");
        assert!(fx.is_empty(), "пока палец на палитре, наружу ничего не уходит");
        k.touch(TouchAction::Move, 1, x + 5.0, y + 5.0, 5, &mut fx);
        k.touch(TouchAction::Up, 1, x + 5.0, y + 5.0, 10, &mut fx);

        let chosen = fx.iter().find_map(|e| match e {
            Effect::ColorChanged(c) => Some(*c),
            _ => None,
        });
        let chosen = chosen.expect("выбор цвета сообщён наружу");
        assert!(chosen != 0);
        assert_eq!(k.frame().bg, chosen);
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));

        // Сохранённый цвет возвращается в set_color: палитра остаётся на месте.
        k.set_color(chosen);
        assert_eq!(k.frame().bg, chosen);
    }

    #[test]
    fn palette_slider_changes_brightness() {
        let mut k = kb();
        open_menu(&mut k);
        tap_kind(&mut k, KeyKind::ColorOpen);
        let (left, top, h) = k.picker_box().unwrap();
        let mut fx = Vec::new();
        // Бегунок слева, самый низ — чёрный.
        k.touch(TouchAction::Down, 1, left + 2.0, top + h, 0, &mut fx);
        k.touch(TouchAction::Up, 1, left + 2.0, top + h, 10, &mut fx);
        assert!(fx.iter().any(|e| matches!(e, Effect::ColorChanged(c) if *c & 0x00FF_FFFF == 0)));
    }

    #[test]
    fn palette_reset_button_restores_standard_color() {
        let mut k = kb();
        k.set_color(0xFF33_6699);
        open_menu(&mut k);
        tap_kind(&mut k, KeyKind::ColorOpen);
        let fx = tap_kind(&mut k, KeyKind::ColorReset);
        assert!(fx.contains(&Effect::ColorChanged(0)));
        assert_eq!(k.frame().bg, COLOR_BG);
    }

    #[test]
    fn palette_closes_on_reset() {
        let mut k = kb();
        open_menu(&mut k);
        tap_kind(&mut k, KeyKind::ColorOpen);
        k.reset(0);
        assert!(!k.menu_open() && k.frame().picker.is_none());
    }

    #[test]
    fn menu_closes_on_reset_but_floating_mode_stays() {
        let mut k = kb();
        k.set_floating(true);
        tap(&mut k, "?123");
        enter_menu(&mut k);
        assert!(k.menu_open());
        k.reset(0);
        assert!(!k.menu_open());
        assert!(k.floating());
        // После сброса снова обычная буквенная раскладка.
        assert!(k.rects.iter().any(|r| r.key.label == "q"));
    }

    #[test]
    fn swipe_does_not_type_in_menu() {
        let mut k = kb();
        tap(&mut k, "?123");
        enter_menu(&mut k);
        assert!(k.glide_geometry().is_none());
    }

    // ------------------------------------------------------------ плавающая панель

    /// Клавиатура в плавающем режиме на «экране» 1000 × 2000 px.
    fn kb_floating() -> Keyboard {
        let mut k = Keyboard::new(1.0, 1.0);
        k.set_lang(Lang::En);
        k.set_screen_height(2000);
        k.set_floating(true);
        k.reset(0);
        let h = k.height_px() as f32;
        k.resize(1000.0, h);
        k
    }

    #[test]
    fn floating_window_is_taller_than_panel_and_panel_sits_at_bottom() {
        let k = kb_floating();
        let panel = k.panel_rect().expect("панель есть");
        assert!(k.height_px() as f32 >= 2000.0 * FLOAT_AREA_FRACTION - 1.0);
        // Панель уже окна и стоит по центру внизу.
        assert!((panel.right - panel.left - 480.0).abs() < 1e-3);
        assert!((panel.center_x() - 500.0).abs() < 1.0);
        assert!(panel.bottom <= k.height_px() as f32);
        assert!(panel.bottom > k.height_px() as f32 - 20.0);
    }

    #[test]
    fn floating_keys_are_inside_the_panel_and_type() {
        let mut k = kb_floating();
        let panel = k.panel_rect().unwrap();
        for kr in &k.rects {
            assert!(kr.hit.left >= panel.left - 0.01 && kr.hit.right <= panel.right + 0.01);
            assert!(kr.hit.top >= panel.top + k.float_handle_h() - 0.01);
            assert!(kr.hit.bottom <= panel.bottom + 0.01);
        }
        let fx = tap(&mut k, "q");
        assert!(fx.contains(&Effect::Commit("q".to_string())));
    }

    #[test]
    fn dragging_the_handle_moves_the_panel_and_reports_position() {
        let mut k = kb_floating();
        let before = k.panel_rect().unwrap();
        let q_before = center(&k, "q");
        let (hx, hy) = (before.center_x(), before.top + 5.0);

        let mut fx = Vec::new();
        let o = k.touch(TouchAction::Down, 1, hx, hy, 0, &mut fx);
        assert!(o.invalidate);
        // Ручка ничего не вводит.
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_))));
        k.touch(TouchAction::Move, 1, hx - 100.0, hy - 300.0, 5, &mut fx);
        let o = k.touch(TouchAction::Up, 1, hx - 100.0, hy - 300.0, 10, &mut fx);
        assert!(o.relayout);

        let after = k.panel_rect().unwrap();
        assert!((after.left - (before.left - 100.0)).abs() < 1.0);
        assert!((after.top - (before.top - 300.0)).abs() < 1.0);
        // Клавиши поехали вместе с панелью.
        let q_after = center(&k, "q");
        assert!((q_after.0 - (q_before.0 - 100.0)).abs() < 1.0);
        assert!((q_after.1 - (q_before.1 - 300.0)).abs() < 1.0);
        assert!(fx.iter().any(|e| matches!(e, Effect::FloatMoved(_, _))));
    }

    #[test]
    fn dragging_is_clamped_to_the_window() {
        let mut k = kb_floating();
        let p = k.panel_rect().unwrap();
        let (hx, hy) = (p.center_x(), p.top + 5.0);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, hx, hy, 0, &mut fx);
        k.touch(TouchAction::Move, 1, -5000.0, -5000.0, 5, &mut fx);
        k.touch(TouchAction::Up, 1, -5000.0, -5000.0, 10, &mut fx);
        let q = k.panel_rect().unwrap();
        assert!(q.left.abs() < 1e-3 && q.top.abs() < 1e-3);
        assert!(k.float_pos_permille() == (0, 0));
    }

    #[test]
    fn panel_position_is_restored_from_settings() {
        let mut k = kb_floating();
        assert!(k.set_float_pos(0, 0));
        let p = k.panel_rect().unwrap();
        assert!(p.left.abs() < 1e-3 && p.top.abs() < 1e-3);
        assert!(!k.set_float_pos(0, 0));
        assert!(k.set_float_pos(1000, 1000));
        let p = k.panel_rect().unwrap();
        assert!((p.right - 1000.0).abs() < 1.0);
    }

    #[test]
    fn toggle_in_menu_leaves_floating_and_restores_full_width() {
        let mut k = kb_floating();
        tap(&mut k, "?123");
        enter_menu(&mut k);
        assert!(k.menu_open());
        // Меню тоже внутри панели.
        let panel = k.panel_rect().unwrap();
        for kr in &k.rects {
            assert!(kr.hit.left >= panel.left - 0.01 && kr.hit.right <= panel.right + 0.01);
        }
        let fx = tap_toggle(&mut k);
        assert!(fx.contains(&Effect::FloatingChanged(false)));
        assert!(k.panel_rect().is_none());
        assert_eq!(k.panel_bound(0), -1);
        // Высота окна вернулась к обычной.
        assert_eq!(k.height_px(), (4.0 * 52.0 + 8.0) as i32);
        let back = k.rects.iter().find(|r| r.key.kind == KeyKind::MenuBack).unwrap();
        assert!(back.hit.left.abs() < 1e-3);
    }

    #[test]
    fn frame_has_panel_and_handle_only_when_floating() {
        let k = kb_floating();
        let f = k.frame();
        assert!(f.panel.is_some() && f.handle.is_some());
        let plain = kb();
        let f = plain.frame();
        assert!(f.panel.is_none() && f.handle.is_none());
    }

    #[test]
    fn panel_bounds_match_panel_rect() {
        let k = kb_floating();
        let p = k.panel_rect().unwrap();
        assert_eq!(k.panel_bound(0), p.left.floor() as i32);
        assert_eq!(k.panel_bound(1), p.top.floor() as i32);
        assert_eq!(k.panel_bound(2), p.right.ceil() as i32);
        assert_eq!(k.panel_bound(3), p.bottom.ceil() as i32);
    }

    // ------------------------------------------------------------ размер клавиатуры (хвостик)

    /// Касание одним пальцем по хвостику без движения.
    fn tap_at(k: &mut Keyboard, x: f32, y: f32) -> (Vec<Effect>, Outcome) {
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        let o = k.touch(TouchAction::Up, 1, x, y, 10, &mut fx);
        (fx, o)
    }

    /// Нажать «↕» в меню: появляется хвостик, окно выше на его высоту (как это делает View).
    fn start_resizing(k: &mut Keyboard) {
        open_menu(k);
        let (fx, o) = {
            let (x, y) = {
                let kr = k.rects.iter().find(|r| r.key.kind == KeyKind::ResizeOpen).expect("кнопки размера нет");
                (kr.hit.center_x(), kr.hit.center_y())
            };
            tap_at(k, x, y)
        };
        assert!(o.relayout, "окно стало выше: View должен пересчитать размер");
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));
        let h = k.height_px() as f32;
        k.resize(1000.0, h);
    }

    #[test]
    fn menu_has_a_resize_button_in_the_settings_row_only_when_docked() {
        let mut k = kb();
        open_menu(&mut k);
        let resize = rect_of(&k, KeyKind::ResizeOpen);
        let back = rect_of(&k, KeyKind::MenuBack);
        let toggle = rect_of(&k, KeyKind::FloatToggle);
        // Того же размера, что и остальные кнопки, в ряду настройки (над рядом с «←») между
        // кнопкой режима и настройками.
        let settings = rect_of(&k, KeyKind::SettingsOpen);
        assert!((resize.right - resize.left - (toggle.right - toggle.left)).abs() < 1e-3);
        assert!((resize.bottom - resize.top - (toggle.bottom - toggle.top)).abs() < 1e-3);
        assert!(resize.left > toggle.right && resize.right < settings.left);
        assert!((resize.top - toggle.top).abs() < 1e-3 && resize.bottom <= back.top + 1e-3);
        let labels: Vec<String> = k.frame().keys.iter().map(|d| d.label.clone()).collect();
        assert!(!labels.contains(&"Размер клавиатуры".to_string()));
        assert!(labels.contains(&"↕".to_string()));

        // В плавающем режиме кнопки нет.
        let mut f = kb_floating();
        tap(&mut f, "?123");
        enter_menu(&mut f);
        assert!(f.rects.iter().all(|r| r.key.kind != KeyKind::ResizeOpen));
    }

    #[test]
    fn resize_button_closes_menu_and_shows_the_tail_above_the_keys() {
        let mut k = kb();
        let before = k.height_px();
        assert!(k.frame().tail.is_none() && k.frame().handle.is_none());
        start_resizing(&mut k);

        assert!(!k.menu_open() && k.resizing());
        // Окно выше на высоту хвостика, клавиши под ним, над фоном прозрачная полоса.
        assert_eq!(k.height_px(), before + 28);
        let f = k.frame();
        assert_eq!(f.body_top, 28.0);
        let tail = f.tail.expect("хвостик нарисован");
        assert!(tail.top == 0.0 && tail.bottom > f.body_top);
        assert!((tail.center_x() - 500.0).abs() < 1e-3);
        assert!(f.handle.is_some());
        assert!(k.rects.iter().all(|r| r.hit.top >= 28.0 - 1e-3));
        // Буквенная раскладка работает.
        let fx = tap(&mut k, "q");
        assert!(fx.contains(&commit("q")));
        // Область касаний для Kotlin.
        assert_eq!(k.tail_bound(1), 0);
        assert_eq!(k.tail_bound(3), 28);
        assert!(k.tail_bound(0) < tail.left as i32 + 1 && k.tail_bound(2) > tail.right as i32 - 1);
    }

    #[test]
    fn dragging_the_tail_up_makes_the_keyboard_taller_and_reports_it() {
        let mut k = kb();
        start_resizing(&mut k);
        let before = k.height_px();
        let (x, y) = (500.0, 14.0);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        // Хвостик ничего не вводит и не нажимает клавиш.
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));
        // Палец ушёл вверх на 40 px по экрану; окно выросло, и его верх уехал на те же 40 px вверх.
        k.set_screen_offset(-40.0);
        let o = k.touch(TouchAction::Move, 1, x, y, 5, &mut fx);
        assert!(o.relayout);
        assert_eq!(k.scale_permille(), 1192);
        assert!(k.height_px() > before + 35);
        // Пока палец на хвостике, наружу ничего не уходит.
        assert!(!fx.iter().any(|e| matches!(e, Effect::ScaleChanged(_))));

        let o = k.touch(TouchAction::Up, 1, x, y, 10, &mut fx);
        assert!(o.relayout);
        assert!(fx.contains(&Effect::ScaleChanged(1192)));
        // Хвостик остаётся: можно подправить.
        assert!(k.resizing());
        // Ряды стали выше, клавиши поехали вместе с ними.
        let h = k.height_px() as f32;
        k.resize(1000.0, h);
        let q = k.rects.iter().find(|r| r.key.label == "q").unwrap();
        assert!((q.hit.bottom - q.hit.top - 52.0 * 1.192).abs() < 0.2);
    }

    #[test]
    fn dragging_the_tail_down_makes_the_keyboard_lower() {
        let mut k = kb();
        start_resizing(&mut k);
        let (x, y) = (500.0, 14.0);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        // Палец вниз на 52 px по экрану (клавиатура ниже, окно ниже — верх окна уехал вниз).
        k.set_screen_offset(52.0);
        k.touch(TouchAction::Move, 1, x, y, 5, &mut fx);
        assert_eq!(k.scale_permille(), 750);
        k.touch(TouchAction::Up, 1, x, y, 10, &mut fx);
        assert!(fx.contains(&Effect::ScaleChanged(750)));
        assert!(k.height_px() < 216 + 28);
    }

    #[test]
    fn size_is_limited_by_min_max_and_by_half_of_the_screen() {
        let mut k = kb();
        start_resizing(&mut k);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, 500.0, 14.0, 0, &mut fx);
        k.set_screen_offset(-5000.0);
        k.touch(TouchAction::Move, 1, 500.0, 14.0, 5, &mut fx);
        assert_eq!(k.scale_permille(), 1600);
        k.set_screen_offset(5000.0);
        k.touch(TouchAction::Move, 1, 500.0, 14.0, 10, &mut fx);
        assert_eq!(k.scale_permille(), 700);
        k.touch(TouchAction::Up, 1, 500.0, 14.0, 15, &mut fx);

        // Низкий экран: выше стандартной клавиатура не растёт, но и стандартная не уменьшается.
        let mut low = kb();
        low.set_screen_height(400);
        assert!(low.set_scale(1600) || low.scale_permille() == 1000);
        assert_eq!(low.scale_permille(), 1000);
        assert_eq!(low.height_px(), 4 * 52 + 8);
        // Высокий экран: предел — SCALE_MAX.
        let mut high = kb();
        high.set_screen_height(2000);
        high.set_scale(5000);
        assert_eq!(high.scale_permille(), 1600);
    }

    #[test]
    fn short_touch_on_the_tail_finishes_resizing() {
        let mut k = kb();
        start_resizing(&mut k);
        let (fx, o) = tap_at(&mut k, 500.0, 14.0);
        assert!(!k.resizing() && k.frame().tail.is_none());
        assert!(o.relayout);
        assert!(!fx.iter().any(|e| matches!(e, Effect::ScaleChanged(_) | Effect::Commit(_))));
        assert_eq!(k.height_px(), 216);
        assert_eq!(k.tail_bound(0), -1);
        // Лёгкое дрожание пальца — всё ещё касание.
        start_resizing(&mut k);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, 500.0, 14.0, 0, &mut fx);
        k.touch(TouchAction::Move, 1, 500.0, 16.0, 5, &mut fx);
        k.touch(TouchAction::Up, 1, 500.0, 16.0, 10, &mut fx);
        assert!(!k.resizing());
        assert_eq!(k.scale_permille(), 1000);
    }

    #[test]
    fn touch_beside_the_tail_goes_to_keys_not_resize() {
        let mut k = kb();
        start_resizing(&mut k);
        // Клавиши под хвостиком работают как обычно, высота не меняется.
        let fx = tap(&mut k, "w");
        assert!(fx.contains(&commit("w")));
        assert!(k.resizing());
        assert_eq!(k.scale_permille(), 1000);
    }

    #[test]
    fn saved_size_is_restored_and_survives_reset_but_tail_does_not() {
        let mut k = kb();
        assert!(k.set_scale(1300));
        assert!(!k.set_scale(1300));
        // Ряды выше: 4 × 67.6 + 8.
        assert_eq!(k.height_px(), (4.0 * 52.0 * 1.3 + 8.0) as i32);
        start_resizing(&mut k);
        assert!(k.resizing());
        k.reset(0);
        assert!(!k.resizing() && k.frame().tail.is_none());
        assert_eq!(k.scale_permille(), 1300);
        // Предел при чтении настроек.
        assert!(k.set_scale(10_000));
        assert_eq!(k.scale_permille(), 1600);
        assert!(k.set_scale(10));
        assert_eq!(k.scale_permille(), 700);
    }

    #[test]
    fn size_applies_to_the_floating_panel_and_floating_mode_drops_the_tail() {
        let mut k = kb_floating();
        let before = k.panel_rect().unwrap();
        k.set_scale(1500);
        let h = k.height_px() as f32;
        k.resize(1000.0, h);
        let after = k.panel_rect().unwrap();
        assert!(after.bottom - after.top > before.bottom - before.top + 90.0);

        let mut d = kb();
        start_resizing(&mut d);
        assert!(d.set_floating(true));
        assert!(!d.resizing() && d.frame().tail.is_none());
    }

    #[test]
    fn cancel_of_a_resize_drag_keeps_the_size_and_reports_it() {
        let mut k = kb();
        start_resizing(&mut k);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, 500.0, 14.0, 0, &mut fx);
        k.set_screen_offset(-52.0);
        k.touch(TouchAction::Move, 1, 500.0, 14.0, 5, &mut fx);
        let o = k.touch(TouchAction::Cancel, 1, 0.0, 0.0, 10, &mut fx);
        assert!(o.relayout);
        assert!(fx.contains(&Effect::ScaleChanged(1250)));
    }
    // ---------------------------------------------------------------- шаблоны

    /// Клавиатура с открытой панелью шаблонов и `n` шаблонами.
    fn kb_tmpl(n: usize) -> Keyboard {
        let mut k = kb();
        open_menu(&mut k);
        k.set_tmpl_count(n);
        tap_kind(&mut k, KeyKind::TemplateOpen);
        assert!(k.tmpl_open());
        k
    }

    #[test]
    fn template_button_is_a_square_after_clip_in_the_bottom_row_and_opens_the_panel() {
        let mut k = kb();
        open_menu(&mut k);
        let toggle = rect_of(&k, KeyKind::FloatToggle);
        let clip = rect_of(&k, KeyKind::ClipOpen);
        let tmpl = rect_of(&k, KeyKind::TemplateOpen);
        assert!((tmpl.right - tmpl.left - (toggle.right - toggle.left)).abs() < 1e-3);
        assert!(tmpl.left > clip.right && (tmpl.top - clip.top).abs() < 1e-3);
        assert!(tmpl.right <= k.width);
        assert!(!k.tmpl_open());

        let fx = tap_kind(&mut k, KeyKind::TemplateOpen);
        assert!(k.tmpl_open() && k.menu_open() && !k.clip_open());
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::FloatToggle));
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::TemplateAdd));
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::MenuBack));

        // В плавающем режиме кнопка тоже есть и стоит правее кнопки буфера.
        let mut f = kb_floating();
        tap(&mut f, "?123");
        enter_menu(&mut f);
        let clip = rect_of(&f, KeyKind::ClipOpen);
        let tmpl = rect_of(&f, KeyKind::TemplateOpen);
        assert!(tmpl.left > clip.right);
    }

    #[test]
    fn template_panel_shows_ten_cards_at_a_time_and_caps_the_count() {
        let mut k = kb_tmpl(10);
        let cards: Vec<Rect> = (0..TEMPLATE_MAX).filter_map(|i| k.tmpl_card(i)).collect();
        assert_eq!(cards.len(), 10);
        // Карточки идут по рядам: 0 и 1 — верхний ряд, 2 — под нулевой.
        let (c0, c1, c2) = (k.tmpl_card(0).unwrap(), k.tmpl_card(1).unwrap(), k.tmpl_card(2).unwrap());
        assert!((c0.top - c1.top).abs() < 1e-3 && c1.left > c0.left);
        assert!(c2.top > c0.top && (c2.left - c0.left).abs() < 1e-3);
        // Больше, чем можно хранить, не показывается; видно сразу не больше десяти.
        assert!(k.set_tmpl_count(100));
        assert_eq!(k.tmpl_scroll_info(1), (TEMPLATE_MAX / 2) as i32);
        assert!(k.tmpl_card(9).is_some() && k.tmpl_card(10).is_none());
        assert!(k.set_tmpl_count(0));
        assert!(k.tmpl_card(0).is_none() && k.tmpl_panel().is_some());
        // Карточек буфера обмена в этой панели нет.
        assert!(k.rects.iter().all(|r| !matches!(r.key.kind, KeyKind::ClipItem(_))));
    }

    #[test]
    fn dragging_the_template_panel_scrolls_by_rows_without_pasting() {
        let mut k = kb_tmpl(TEMPLATE_MAX);
        assert_eq!(k.tmpl_scroll_info(0), 0);
        let first = k.tmpl_card(0).unwrap();
        let cell_h = first.bottom - first.top;
        let (x, y) = (first.center_x(), first.center_y() + 3.0 * cell_h);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        // Палец вверх на две карточки: панель сдвигается на два ряда.
        k.touch(TouchAction::Move, 1, x, y - 2.0 * cell_h, 5, &mut fx);
        assert_eq!(k.tmpl_scroll_info(0), 2);
        assert!(k.tmpl_card(0).is_none() && k.tmpl_card(4).is_some() && k.tmpl_card(13).is_some());
        assert!(k.tmpl_card(14).is_none());
        k.touch(TouchAction::Up, 1, x, y - 2.0 * cell_h, 10, &mut fx);
        assert!(!fx.iter().any(|e| matches!(e, Effect::TemplatePaste(_) | Effect::TemplateEdit(_))));
        assert!(k.tmpl_open());

        // Вниз сильно дальше начала — не уходит выше первого ряда.
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 20, &mut fx);
        k.touch(TouchAction::Move, 1, x, y + 10.0 * cell_h, 25, &mut fx);
        k.touch(TouchAction::Up, 1, x, y + 10.0 * cell_h, 30, &mut fx);
        assert_eq!(k.tmpl_scroll_info(0), 0);

        // Вверх сильно дальше конца — останавливается на последнем экране.
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 40, &mut fx);
        k.touch(TouchAction::Move, 1, x, y - 20.0 * cell_h, 45, &mut fx);
        k.touch(TouchAction::Up, 1, x, y - 20.0 * cell_h, 50, &mut fx);
        assert_eq!(k.tmpl_scroll_info(0), k.tmpl_scroll_info(1) - k.tmpl_scroll_info(2));
        assert!(k.tmpl_card(TEMPLATE_MAX - 1).is_some());
    }

    #[test]
    fn short_tap_on_a_scrolled_template_card_still_pastes_it() {
        let mut k = kb_tmpl(TEMPLATE_MAX);
        let first = k.tmpl_card(0).unwrap();
        let cell_h = first.bottom - first.top;
        let (x, y) = (first.center_x(), first.center_y() + 3.0 * cell_h);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Move, 1, x, y - 2.0 * cell_h, 5, &mut fx);
        k.touch(TouchAction::Up, 1, x, y - 2.0 * cell_h, 10, &mut fx);
        let r = k.tmpl_card(6).unwrap();
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, r.center_x(), r.center_y(), 100, &mut fx);
        k.touch(TouchAction::Up, 1, r.center_x(), r.center_y(), 110, &mut fx);
        assert!(fx.contains(&Effect::TemplatePaste(6)));
    }

    #[test]
    fn tapping_a_template_card_pastes_it_and_returns_to_letters() {
        let mut k = kb_tmpl(4);
        let (x, y) = {
            let r = k.tmpl_card(2).unwrap();
            (r.center_x(), r.center_y())
        };
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Up, 1, x, y, 10, &mut fx);
        assert!(fx.contains(&Effect::TemplatePaste(2)));
        assert!(!k.menu_open() && !k.tmpl_open());
    }

    #[test]
    fn long_press_on_a_template_card_opens_the_editor_and_does_not_paste() {
        let mut k = kb_tmpl(4);
        let (x, y) = {
            let r = k.tmpl_card(1).unwrap();
            (r.center_x(), r.center_y())
        };
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.tick(LONG_PRESS_MS + 1, &mut fx);
        k.touch(TouchAction::Up, 1, x, y, LONG_PRESS_MS + 20, &mut fx);
        assert!(fx.contains(&Effect::TemplateEdit(1)));
        assert!(!fx.iter().any(|e| matches!(e, Effect::TemplatePaste(_))));
        assert!(k.tmpl_open());
    }

    #[test]
    fn template_add_button_asks_for_the_editor_and_back_returns_to_menu_then_symbols() {
        let mut k = kb_tmpl(2);
        let fx = tap_kind(&mut k, KeyKind::TemplateAdd);
        assert!(fx.contains(&Effect::TemplateAdd));
        assert!(k.tmpl_open(), "панель остаётся открытой");

        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(k.menu_open() && !k.tmpl_open());
        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(!k.menu_open());
    }

    #[test]
    fn template_panel_survives_restart_but_not_reset() {
        let mut k = kb_tmpl(3);
        k.restart(0);
        assert!(k.tmpl_open() && k.tmpl_card(0).is_some());
        k.reset(0);
        assert!(!k.tmpl_open() && !k.menu_open());
    }

    // ---------------------------------------------------------------- буфер обмена

    /// Клавиатура с открытой панелью буфера обмена и `n` записями.
    fn kb_clip(n: usize) -> Keyboard {
        let mut k = kb();
        open_menu(&mut k);
        k.set_clip_count(n);
        tap_kind(&mut k, KeyKind::ClipOpen);
        assert!(k.clip_open());
        k
    }

    #[test]
    fn clip_button_is_after_ai_in_the_bottom_row_and_opens_the_panel() {
        let mut k = kb();
        open_menu(&mut k);
        let toggle = rect_of(&k, KeyKind::FloatToggle);
        let ai = rect_of(&k, KeyKind::AiOpen);
        let clip = rect_of(&k, KeyKind::ClipOpen);
        assert!((clip.right - clip.left - (toggle.right - toggle.left)).abs() < 1e-3);
        assert!(clip.left > ai.right && (clip.top - ai.top).abs() < 1e-3);
        assert!(!k.clip_open());

        let fx = tap_kind(&mut k, KeyKind::ClipOpen);
        assert!(k.clip_open() && k.menu_open());
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));
        // Кнопок меню в панели нет: остались «🗑» и «←».
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::FloatToggle));
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::ClipClear));
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::MenuBack));

        // В плавающем режиме кнопка тоже есть и стоит правее кнопки «AI».
        let mut f = kb_floating();
        tap(&mut f, "?123");
        enter_menu(&mut f);
        let ai = rect_of(&f, KeyKind::AiOpen);
        let clip = rect_of(&f, KeyKind::ClipOpen);
        assert!(clip.left > ai.right);
    }

    #[test]
    fn clip_panel_shows_up_to_ten_cards_in_two_columns() {
        let k = kb_clip(10);
        let cards: Vec<Rect> = (0..CLIP_MAX).filter_map(|i| k.clip_card(i)).collect();
        assert_eq!(cards.len(), 10);
        // Запись 0 — вверху слева, 1 — под ней, 5 — вверху второй колонки.
        assert!(cards[1].top > cards[0].bottom - 1e-3 && (cards[1].left - cards[0].left).abs() < 1e-3);
        assert!(cards[5].left > cards[0].right && (cards[5].top - cards[0].top).abs() < 1e-3);
        // Карточки не залезают на левую колонку кнопок.
        let back = rect_of(&k, KeyKind::MenuBack);
        assert!(cards.iter().all(|c| c.left > back.right));
        let panel = k.clip_panel().expect("область панели");
        assert!(cards.iter().all(|c| c.left >= panel.left && c.right <= panel.right));
        // Больше десяти не бывает.
        let mut k = kb_clip(3);
        assert!(k.set_clip_count(25));
        assert!(k.clip_card(9).is_some() && k.clip_card(10).is_none());
        // Пустой буфер — карточек нет, а область панели есть.
        assert!(k.set_clip_count(0));
        assert!(k.clip_card(0).is_none() && k.clip_panel().is_some());
    }

    #[test]
    fn close_panels_returns_to_letters_without_pasting() {
        let mut k = kb_clip(3);
        assert!(k.close_panels());
        assert!(!k.menu_open() && !k.clip_open());
        assert!(!k.close_panels(), "закрывать больше нечего");
        let mut t = kb_tmpl(3);
        assert!(t.close_panels());
        assert!(!t.menu_open() && !t.tmpl_open());
    }

    #[test]
    fn tapping_a_clip_card_pastes_it_and_returns_to_letters() {
        let mut k = kb_clip(4);
        let (x, y) = {
            let r = k.clip_card(2).unwrap();
            ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0)
        };
        let (fx, _) = tap_at(&mut k, x, y);
        assert!(fx.contains(&Effect::ClipPaste(2)));
        assert!(!k.menu_open() && !k.clip_open());
        assert!(k.rects.iter().any(|r| r.key.label == "q" || r.key.label == "й"));
    }

    #[test]
    fn long_press_on_a_clip_card_deletes_it_and_keeps_the_panel() {
        let mut k = kb_clip(4);
        let (x, y) = {
            let r = k.clip_card(1).unwrap();
            ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0)
        };
        let mut fx = Vec::new();
        let o = k.touch(TouchAction::Down, 1, x, y, 1000, &mut fx);
        assert!(o.start_tick);
        fx.clear();
        k.tick(1000 + LONG_PRESS_MS, &mut fx);
        assert!(fx.contains(&Effect::ClipDelete(1)));
        fx.clear();
        k.touch(TouchAction::Up, 1, x, y, 1500, &mut fx);
        assert!(!fx.iter().any(|e| matches!(e, Effect::ClipPaste(_))), "после удаления не вставляем");
        assert!(k.clip_open());
        // Kotlin убрал запись и сообщил новое число: карточек стало меньше.
        assert!(k.set_clip_count(3));
        assert!(k.clip_card(2).is_some() && k.clip_card(3).is_none());
    }

    #[test]
    fn clip_clear_button_asks_to_clear_and_back_returns_to_menu_then_symbols() {
        let mut k = kb_clip(2);
        let fx = tap_kind(&mut k, KeyKind::ClipClear);
        assert!(fx.contains(&Effect::ClipClear));
        assert!(k.clip_open(), "панель остаётся открытой");

        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(k.menu_open() && !k.clip_open());
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::FloatToggle));
        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(!k.menu_open());
    }

    #[test]
    fn clip_panel_survives_restart_but_not_reset() {
        let mut k = kb_clip(3);
        k.restart(0);
        assert!(k.clip_open() && k.clip_card(0).is_some());
        k.reset(0);
        assert!(!k.clip_open() && !k.menu_open());
    }

    // ----- Кнопки буфера и частых фраз в ряду ИИ-кнопок, второй ряд на раскладке цифр -----

    fn kb_row() -> Keyboard {
        let mut k = kb_lang(Lang::Ru);
        k.set_extra_row(true);
        k
    }

    fn stub_count(k: &Keyboard) -> usize {
        k.rects.iter().filter(|r| r.key.kind == KeyKind::Stub).count()
    }

    fn touch_up(k: &mut Keyboard, label: &str) -> Outcome {
        let (x, y) = center(k, label);
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Up, 1, x, y, 10, &mut fx)
    }

    #[test]
    fn smile_clip_and_template_buttons_sit_in_the_ai_row_as_label_less_icons() {
        let k = kb_row();
        let ai = rect_of(&k, KeyKind::AiOpen);
        let emoji = rect_of(&k, KeyKind::AiEmoji);
        let clip = rect_of(&k, KeyKind::ClipOpen);
        let tmpl = rect_of(&k, KeyKind::TemplateOpen);
        let rewrite = rect_of(&k, KeyKind::AiRewrite);
        for r in [clip, tmpl] {
            assert!((r.top - ai.top).abs() < 1e-3 && (r.bottom - ai.bottom).abs() < 1e-3);
        }
        assert!(clip.left >= emoji.right && tmpl.left >= clip.right && tmpl.right <= rewrite.left);
        for kr in k
            .rects
            .iter()
            .filter(|r| matches!(r.key.kind, KeyKind::ClipOpen | KeyKind::TemplateOpen | KeyKind::AiEmoji))
        {
            assert!(kr.key.label.is_empty(), "значок рисует icons, подписи нет");
        }
        // На буквенной раскладке значков четыре: «:)», буфер, фразы и обновление (над «з»).
        assert_eq!(k.frame().icons.len(), 4);
    }

    #[test]
    fn clip_button_in_the_ai_row_opens_the_panel_and_back_returns_to_the_keyboard() {
        let mut k = kb_row();
        k.set_clip_count(3);
        let fx = tap_kind(&mut k, KeyKind::ClipOpen);
        assert!(k.clip_open() && k.menu_open() && !k.tmpl_open());
        assert!(!fx.iter().any(|e| matches!(e, Effect::Commit(_) | Effect::SendKey(_))));
        assert!(k.clip_card(0).is_some());
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::ClipClear));
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::FloatToggle));
        // «←» не ведёт в меню настроек, а закрывает всё сразу.
        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(!k.menu_open() && !k.clip_open());
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::AiOpen));
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::MenuBack));
    }

    #[test]
    fn template_button_in_the_ai_row_opens_the_panel_and_back_returns_to_the_keyboard() {
        let mut k = kb_row();
        k.set_tmpl_count(4);
        tap_kind(&mut k, KeyKind::TemplateOpen);
        assert!(k.tmpl_open() && !k.clip_open());
        assert!(k.tmpl_card(0).is_some());
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::TemplateAdd));
        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(!k.menu_open() && !k.tmpl_open());
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::TemplateOpen));
        // Панель, открытая из ряда, переживает restart и закрывается тем же «←».
        tap_kind(&mut k, KeyKind::TemplateOpen);
        k.restart(0);
        assert!(k.tmpl_open());
        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(!k.menu_open());
    }

    #[test]
    fn pasting_from_a_panel_opened_in_the_ai_row_closes_it() {
        let mut k = kb_row();
        k.set_clip_count(2);
        tap_kind(&mut k, KeyKind::ClipOpen);
        let fx = tap_kind(&mut k, KeyKind::ClipItem(0));
        assert!(fx.contains(&Effect::ClipPaste(0)));
        assert!(!k.menu_open() && !k.clip_open());

        k.set_tmpl_count(2);
        tap_kind(&mut k, KeyKind::TemplateOpen);
        let fx = tap_kind(&mut k, KeyKind::TemplateItem(1));
        assert!(fx.contains(&Effect::TemplatePaste(1)));
        assert!(!k.menu_open() && !k.tmpl_open());
        // Закрытая панель не оставляет «←» от прошлого раза: меню настроек потом открывается как обычно.
        tap(&mut k, "?123");
        enter_menu(&mut k);
        assert!(k.menu_open());
        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(!k.menu_open());
    }

    #[test]
    fn menu_drops_clip_and_templates_when_the_ai_row_has_them_but_keeps_them_otherwise() {
        let mut k = kb_row();
        open_menu(&mut k);
        assert!(k.rects.iter().all(|r| {
            !matches!(r.key.kind, KeyKind::ClipOpen | KeyKind::TemplateOpen)
        }));
        let words = rect_of(&k, KeyKind::WordsOpen);
        let back = rect_of(&k, KeyKind::MenuBack);
        assert!((words.top - back.top).abs() < 3.0);
        assert!(words.right <= k.width);
        // «AI» в меню не дублируется: она в ряду над буквами.
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::AiOpen || r.rect.top < back.top));

        // Ряд ИИ-кнопок выключен: кнопки не пропадают, они остаются в меню.
        let mut k = kb();
        open_menu(&mut k);
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::ClipOpen));
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::TemplateOpen));
        // И «←» из панели, открытой в меню, по-прежнему ведёт в меню, а не на клавиатуру.
        tap_kind(&mut k, KeyKind::ClipOpen);
        tap_kind(&mut k, KeyKind::MenuBack);
        assert!(k.menu_open() && !k.clip_open());
    }

    #[test]
    fn digit_layout_shows_only_the_empty_row_instead_of_the_ai_row() {
        let mut k = kb_row();
        let low = k.height_px();
        let row_top = rect_of(&k, KeyKind::AiOpen).top;

        let out = touch_up(&mut k, "?123");
        assert!(!out.relayout, "рядов столько же: высота не меняется");
        assert_eq!(k.height_px(), low);
        assert!(k.rects.iter().all(|r| !matches!(
            r.key.kind,
            KeyKind::AiOpen | KeyKind::ClipOpen | KeyKind::TemplateOpen | KeyKind::AiStyle
        )));
        let stubs: Vec<Rect> = k
            .rects
            .iter()
            .filter(|r| r.key.kind == KeyKind::Stub && (r.rect.top - row_top).abs() < 1e-3)
            .map(|r| r.rect)
            .collect();
        assert_eq!(stubs.len(), 8, "восемь заглушек, а правее — модель и «≡»");
        let model = rect_of(&k, KeyKind::ModelNext);
        let drop = rect_of(&k, KeyKind::MenuDrop);
        assert!((model.top - row_top).abs() < 1e-3 && (drop.top - row_top).abs() < 1e-3);
        assert!(stubs.iter().all(|s| s.right <= model.left + 1e-3));
        assert!(model.right <= drop.left + 1e-3, "модель левее «≡», «≡» — самая правая");
        let digit = k.rects.iter().find(|r| r.key.label == "1").expect("цифры на месте").rect;
        for stub in &stubs {
            assert!((stub.top - row_top).abs() < 1e-3);
            assert!(stub.bottom <= digit.top);
        }
        // Нажатие на заглушку ничего не вводит.
        let (x, y) = (stubs[3].center_x(), stubs[3].center_y());
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 1, x, y, 0, &mut fx);
        k.touch(TouchAction::Up, 1, x, y, 10, &mut fx);
        assert!(fx.iter().all(|e| *e == Effect::Haptic));

        // Обратно на буквы: ряд ИИ-кнопок на месте.
        touch_up(&mut k, "ABC");
        assert_eq!(k.height_px(), low);
        rect_of(&k, KeyKind::AiOpen);
    }

    #[test]
    fn no_second_row_on_digits_without_the_ai_row_and_no_relayout_for_it() {
        let mut k = kb();
        let low = k.height_px();
        let out = touch_up(&mut k, "?123");
        assert!(!out.relayout);
        assert_eq!(k.height_px(), low);
        // Единственная заглушка — пустая кнопка на месте убранной шестерёнки (третий ряд слева).
        assert_eq!(stub_count(&k), 1);
    }

    fn tap_key(k: &mut Keyboard, kind: KeyKind) -> Outcome {
        let hit = k.rects.iter().find(|kr| kr.key.kind == kind).unwrap().hit;
        let (x, y) = (hit.center_x(), hit.center_y());
        let mut fx = Vec::new();
        k.touch(TouchAction::Down, 0, x, y, 0, &mut fx);
        k.touch(TouchAction::Up, 0, x, y, 10, &mut fx)
    }

    #[test]
    fn format_row_hides_after_any_other_key_and_the_window_shrinks() {
        for kind in [KeyKind::Char, KeyKind::ToSymbols, KeyKind::Space] {
            let mut k = kb();
            k.set_extra_row(true);
            let closed = k.height_px();
            assert!(tap_key(&mut k, KeyKind::FormatOpen).relayout);
            assert!(k.height_px() > closed);
            assert!(!tap_key(&mut k, KeyKind::Format(1)).relayout);
            assert!(k.format_open);
            k.set_format(1);
            assert!(tap_key(&mut k, kind).relayout);
            assert!(!k.format_open);
            assert_eq!(k.format, 1);
            assert_eq!(k.height_px(), closed);
        }
    }

    // ------------------------------------------- крайняя кнопка ряда и выпадающее меню «≡»

    /// Клавиатура на раскладке знаков с включённым дополнительным рядом: там стоят «≡» и модель.
    fn extra_kb() -> Keyboard {
        let mut k = kb_lang(Lang::Ru);
        k.set_extra_row(true);
        tap_kind(&mut k, KeyKind::ToSymbols);
        k
    }

    #[test]
    fn model_button_is_left_of_the_dropdown_one_and_asks_for_the_next_model() {
        let mut k = extra_kb();
        let model = rect_of(&k, KeyKind::ModelNext);
        let drop = rect_of(&k, KeyKind::MenuDrop);
        assert!(model.right <= drop.left + 1e-3, "модель левее «≡»");
        assert!((model.right - drop.left).abs() < 20.0, "они соседние");
        assert!(drop.right >= k.width - 20.0, "«≡» — самая правая");
        assert!(tap_kind(&mut k, KeyKind::ModelNext).contains(&Effect::ModelNext));
        // Эффект не зависит от числа моделей: считает по кругу Kotlin.
        k.set_model(0, 3);
        assert!(tap_kind(&mut k, KeyKind::ModelNext).contains(&Effect::ModelNext));
    }

    #[test]
    fn model_button_label_shows_number_of_the_chosen_model() {
        let mut k = extra_kb();
        let label = |k: &Keyboard| {
            let kr = k.rects.iter().find(|r| r.key.kind == KeyKind::ModelNext).unwrap();
            k.label_for(&kr.key)
        };
        assert_eq!(label(&k), "Мод.");
        k.set_model(1, 3);
        assert_eq!(label(&k), "2/3");
        k.set_model(7, 3);
        assert_eq!(label(&k), "3/3", "номер не больше числа моделей");
        k.set_model(0, 0);
        assert_eq!(label(&k), "Мод.");
    }

    #[test]
    fn dropdown_stands_above_its_button_and_is_only_as_wide_as_needed() {
        let mut k = extra_kb();
        let closed = k.height_px();
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::ColorOpen));
        assert!(tap_key(&mut k, KeyKind::MenuDrop).relayout);
        assert!(k.height_px() > closed);

        let button = rect_of(&k, KeyKind::MenuDrop);
        let kinds = [
            KeyKind::ColorOpen,
            KeyKind::FloatToggle,
            KeyKind::ResizeOpen,
            KeyKind::SettingsOpen,
            KeyKind::UpdateOpen,
            KeyKind::WordsOpen,
        ];
        let rects: Vec<Rect> = kinds.iter().map(|&kind| rect_of(&k, kind)).collect();
        for r in &rects {
            assert!(r.bottom <= button.top, "ряд над дополнительным рядом");
        }
        // Кнопки стоят подряд в один ряд и не шире клавиатуры; места занимают меньше, чем весь ряд.
        for pair in rects.windows(2) {
            assert!(pair[0].right <= pair[1].left + 1e-3);
            assert!((pair[0].top - pair[1].top).abs() < 1e-3);
        }
        let (first, last) = (rects[0], rects[rects.len() - 1]);
        assert!(first.left >= 0.0 && last.right <= k.width + 1e-3);
        let key_w = button.right - button.left;
        assert!(last.right - first.left < key_w * 9.0, "не на весь ряд");
        // Меню прижато к кнопке «≡»: она под одной из кнопок меню.
        assert!(rects.iter().any(|r| r.left <= button.center_x() && button.center_x() <= r.right));
    }

    #[test]
    fn dropdown_has_no_resize_button_in_floating_mode() {
        let mut k = extra_kb();
        k.set_floating(true);
        tap_kind(&mut k, KeyKind::MenuDrop);
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::SettingsOpen));
        assert!(k.rects.iter().all(|r| r.key.kind != KeyKind::ResizeOpen));
    }

    #[test]
    fn dropdown_in_floating_mode_stands_above_the_extra_row_inside_the_panel() {
        let mut k = extra_kb();
        k.set_screen_height(2000);
        k.set_floating(true);
        let h = k.height_px() as f32;
        k.resize(1000.0, h);
        let before = k.panel_rect().unwrap();
        let row_h = k.row_height();
        assert!(tap_key(&mut k, KeyKind::MenuDrop).relayout, "панель выросла — окно надо пересчитать");
        let after = k.panel_rect().unwrap();
        let grown = (after.bottom - after.top) - (before.bottom - before.top);
        assert!((grown - row_h).abs() < 1e-2, "панель выше ровно на один ряд");
        let button = rect_of(&k, KeyKind::MenuDrop);
        let inner_top = after.top + k.float_handle_h();
        for kind in [
            KeyKind::ColorOpen,
            KeyKind::FloatToggle,
            KeyKind::SettingsOpen,
            KeyKind::UpdateOpen,
            KeyKind::WordsOpen,
        ] {
            let r = rect_of(&k, kind);
            assert!(r.bottom <= button.top + 1e-3, "ряд над дополнительным рядом, а не под ним");
            assert!(r.top >= inner_top - 1e-3, "внутри панели, под ручкой");
        }
        // Закрыли — панель снова обычной высоты.
        assert!(tap_key(&mut k, KeyKind::MenuDrop).relayout);
        let closed = k.panel_rect().unwrap();
        assert!(((closed.bottom - closed.top) - (before.bottom - before.top)).abs() < 1e-2);
    }

    #[test]
    fn dropdown_buttons_do_what_the_menu_buttons_do_and_close_it() {
        for (kind, effect) in [
            (KeyKind::SettingsOpen, Effect::OpenSettings),
            (KeyKind::UpdateOpen, Effect::CheckUpdate),
            (KeyKind::WordsOpen, Effect::OpenWords),
        ] {
            let mut k = extra_kb();
            let closed = k.height_px();
            tap_kind(&mut k, KeyKind::MenuDrop);
            assert!(tap_kind(&mut k, kind).contains(&effect));
            assert!(!k.drop_open, "после кнопки меню закрыто");
            assert_eq!(k.height_px(), closed);
            assert!(k.rects.iter().all(|r| r.key.kind != kind));
        }
        let mut k = extra_kb();
        tap_kind(&mut k, KeyKind::MenuDrop);
        assert!(tap_kind(&mut k, KeyKind::FloatToggle).contains(&Effect::FloatingChanged(true)));
    }

    #[test]
    fn dropdown_second_tap_on_its_button_and_any_other_key_close_it() {
        let mut k = extra_kb();
        let closed = k.height_px();
        tap_kind(&mut k, KeyKind::MenuDrop);
        assert!(k.drop_open);
        tap_kind(&mut k, KeyKind::MenuDrop);
        assert!(!k.drop_open && k.height_px() == closed);
        tap_kind(&mut k, KeyKind::MenuDrop);
        tap(&mut k, "1");
        assert!(!k.drop_open && k.height_px() == closed);
    }

    #[test]
    fn dropdown_and_format_row_never_stand_together() {
        let mut k = extra_kb();
        tap_kind(&mut k, KeyKind::MenuDrop);
        assert!(k.drop_open && !k.format_open);
        // «ABC» закрывает выпадающее меню; «Aa» открывает ряд оформления на буквах.
        tap_kind(&mut k, KeyKind::ToLetters);
        assert!(!k.drop_open);
        tap_kind(&mut k, KeyKind::FormatOpen);
        assert!(k.format_open && !k.drop_open);
    }

    #[test]
    fn dropdown_palette_back_returns_straight_to_the_keyboard() {
        let mut k = extra_kb();
        tap_kind(&mut k, KeyKind::MenuDrop);
        tap_kind(&mut k, KeyKind::ColorOpen);
        assert!(k.menu_open() && k.frame().picker.is_some());
        tap(&mut k, "←");
        assert!(!k.menu_open() && k.frame().picker.is_none());
        assert!(k.rects.iter().any(|r| r.key.kind == KeyKind::Char));
    }

    #[test]
    fn dropdown_resize_button_starts_resizing() {
        let mut k = extra_kb();
        tap_kind(&mut k, KeyKind::MenuDrop);
        tap_kind(&mut k, KeyKind::ResizeOpen);
        assert!(k.resizing());
        assert!(!k.drop_open);
    }
}
