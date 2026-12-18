// Версия: 3.5 (18.12)
//! JNI-слой: Kotlin-оболочки (Service / View) вызывают функции отсюда.
//! Состояние клавиатуры живёт здесь, в одном экземпляре на процесс.
//! Все вызовы приходят из главного потока приложения.

#![allow(non_snake_case)]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard};

use jni::errors::Result as JResult;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jfloat, jint, jintArray, jlong, jstring};
use jni::JNIEnv;

use crate::color::{self, Picker};
use crate::dictionary;
use crate::keyboard::{field_word, Effect, Keyboard, PickerFrame, Rect, TouchAction};
use crate::layout::Lang;
use crate::settings;

/// HapticFeedbackConstants.KEYBOARD_TAP
const HAPTIC_KEYBOARD_TAP: i32 = 3;

struct Ui {
    kb: Keyboard,
    service: GlobalRef,
    view: GlobalRef,
    paint: GlobalRef,
}

static UI: Mutex<Option<Ui>> = Mutex::new(None);

fn lock() -> MutexGuard<'static, Option<Ui>> {
    UI.lock().unwrap_or_else(|e| e.into_inner())
}

/// Паника не должна пересекать границу JNI и убивать процесс клавиатуры.
fn guard<R>(default: R, f: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(default)
}

fn clear_exception(env: &mut JNIEnv) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
}

// ---------------------------------------------------------------- эффекты

fn run_effects(env: &mut JNIEnv, service: &GlobalRef, view: &GlobalRef, effects: Vec<Effect>) {
    for effect in effects {
        let result: JResult<()> = match effect {
            Effect::Commit(text) => env.new_string(text.as_str()).and_then(|s| {
                let r = env
                    .call_method(
                        service,
                        "commit",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&s)],
                    )
                    .map(|_| ());
                let _ = env.delete_local_ref(s);
                r
            }),
            Effect::CommitSpaced { after, text } => env.new_string(after.as_str()).and_then(|a| {
                let s = env.new_string(text.as_str())?;
                let r = env
                    .call_method(
                        service,
                        "commitSpaced",
                        "(Ljava/lang/String;Ljava/lang/String;)V",
                        &[JValue::Object(&a), JValue::Object(&s)],
                    )
                    .map(|_| ());
                let _ = env.delete_local_ref(s);
                let _ = env.delete_local_ref(a);
                r
            }),
            Effect::CommitGlide(text) => env.new_string(text.as_str()).and_then(|s| {
                let r = env
                    .call_method(
                        service,
                        "commitGlide",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&s)],
                    )
                    .map(|_| ());
                let _ = env.delete_local_ref(s);
                r
            }),
            Effect::DeleteWord { word, after } => env.new_string(word.as_str()).and_then(|w| {
                let a = env.new_string(after.as_str())?;
                let r = env
                    .call_method(
                        service,
                        "deleteWord",
                        "(Ljava/lang/String;Ljava/lang/String;)V",
                        &[JValue::Object(&w), JValue::Object(&a)],
                    )
                    .map(|_| ());
                let _ = env.delete_local_ref(a);
                let _ = env.delete_local_ref(w);
                r
            }),
            Effect::SendKey(code) => env
                .call_method(service, "sendKey", "(I)V", &[JValue::Int(code)])
                .map(|_| ()),
            Effect::EditorAction(action) => env
                .call_method(service, "editorAction", "(I)V", &[JValue::Int(action)])
                .map(|_| ()),
            Effect::Haptic => env
                .call_method(
                    view,
                    "performHapticFeedback",
                    "(I)Z",
                    &[JValue::Int(HAPTIC_KEYBOARD_TAP)],
                )
                .map(|_| ()),
            Effect::LangChanged(code) => env
                .call_method(service, "onLangChanged", "(I)V", &[JValue::Int(code)])
                .map(|_| ()),
            Effect::FloatingChanged(on) => env
                .call_method(
                    service,
                    "onFloatingChanged",
                    "(Z)V",
                    &[JValue::Bool(on as jboolean)],
                )
                .map(|_| ()),
            Effect::FloatMoved(x, y) => env
                .call_method(
                    service,
                    "onFloatMoved",
                    "(II)V",
                    &[JValue::Int(x), JValue::Int(y)],
                )
                .map(|_| ()),
            Effect::ScaleChanged(permille) => env
                .call_method(service, "onScaleChanged", "(I)V", &[JValue::Int(permille)])
                .map(|_| ()),
            Effect::OpenSettings => env
                .call_method(service, "openSettings", "()V", &[])
                .map(|_| ()),
            Effect::OpenAi => env
                .call_method(service, "openAi", "()V", &[])
                .map(|_| ()),
            Effect::OpenWords => env
                .call_method(service, "openWords", "()V", &[])
                .map(|_| ()),
            Effect::CheckUpdate => env
                .call_method(service, "checkForUpdate", "()V", &[])
                .map(|_| ()),
            Effect::ClipPaste(n) => env
                .call_method(service, "onClipPaste", "(I)V", &[JValue::Int(n as i32)])
                .map(|_| ()),
            Effect::ClipDelete(n) => env
                .call_method(service, "onClipDelete", "(I)V", &[JValue::Int(n as i32)])
                .map(|_| ()),
            Effect::ClipClear => env
                .call_method(service, "onClipClear", "()V", &[])
                .map(|_| ()),
            Effect::TemplatePaste(n) => env
                .call_method(service, "onTemplatePaste", "(I)V", &[JValue::Int(n as i32)])
                .map(|_| ()),
            Effect::TemplateEdit(n) => env
                .call_method(service, "onTemplateEdit", "(I)V", &[JValue::Int(n as i32)])
                .map(|_| ()),
            Effect::AiFix => env
                .call_method(service, "onAiFix", "()V", &[])
                .map(|_| ()),
            Effect::AiContinue => env
                .call_method(service, "onAiContinue", "()V", &[])
                .map(|_| ()),
            Effect::AiRewrite => env
                .call_method(service, "onAiRewrite", "()V", &[])
                .map(|_| ()),
            Effect::AiTask => env
                .call_method(service, "onAiTask", "()V", &[])
                .map(|_| ()),
            Effect::AiEmoji => env
                .call_method(service, "onAiEmoji", "()V", &[])
                .map(|_| ()),
            Effect::AiStyle(style) => env
                .call_method(service, "onAiStyle", "(I)V", &[JValue::Int(style)])
                .map(|_| ()),
            Effect::ModelNext => env
                .call_method(service, "onModelNext", "()V", &[])
                .map(|_| ()),
            Effect::Format(bit) => env
                .call_method(service, "onFormat", "(I)V", &[JValue::Int(bit.into())])
                .map(|_| ()),
            Effect::TemplateAdd => env
                .call_method(service, "onTemplateAdd", "()V", &[])
                .map(|_| ()),
            Effect::ColorChanged(value) => env
                .call_method(
                    service,
                    "onColorChanged",
                    "(I)V",
                    &[JValue::Int(value as i32)],
                )
                .map(|_| ()),
            Effect::LearnWord(typed, lang) => {
                let lang = Lang::from_code(lang);
                // Запоминаем слово в том виде, в каком оно стоит в поле ввода.
                env.call_method(service, "wordBeforeCursor", "()Ljava/lang/String;", &[])
                    .and_then(|v| v.l())
                    .and_then(|o| {
                        let o = JString::from(o);
                        let field: String = env.get_string(&o)?.into();
                        let _ = env.delete_local_ref(o);
                        // Личный словарь живёт в Rust; Kotlin просим сохранить его в файл.
                        match field_word(lang, &typed, &field) {
                            Some(word) if dictionary::user_learn(lang, &word) => env
                                .call_method(service, "onUserWordsChanged", "()V", &[])
                                .map(|_| ()),
                            _ => Ok(()),
                        }
                    })
            }
        };
        if result.is_err() {
            clear_exception(env);
        }
    }
}

// ------------------------------------------------------------ точки входа

fn attach_impl(
    env: &mut JNIEnv,
    service: &JObject,
    view: &JObject,
    density: f32,
    sp: f32,
) -> JResult<()> {
    let service = env.new_global_ref(service)?;
    let view = env.new_global_ref(view)?;

    // Paint(ANTI_ALIAS_FLAG) с выравниванием текста по центру.
    let paint_obj = env.new_object("android/graphics/Paint", "(I)V", &[JValue::Int(1)])?;
    let center = env
        .get_static_field(
            "android/graphics/Paint$Align",
            "CENTER",
            "Landroid/graphics/Paint$Align;",
        )?
        .l()?;
    env.call_method(
        &paint_obj,
        "setTextAlign",
        "(Landroid/graphics/Paint$Align;)V",
        &[JValue::Object(&center)],
    )?;
    let paint = env.new_global_ref(&paint_obj)?;

    *lock() = Some(Ui {
        kb: Keyboard::new(density, sp),
        service,
        view,
        paint,
    });
    Ok(())
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_attach(
    mut env: JNIEnv,
    _class: JClass,
    service: JObject,
    view: JObject,
    density: jfloat,
    sp: jfloat,
) {
    guard((), || {
        if attach_impl(&mut env, &service, &view, density, sp).is_err() {
            clear_exception(&mut env);
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_height(_env: JNIEnv, _class: JClass) -> jint {
    guard(0, || match lock().as_ref() {
        Some(ui) => ui.kb.height_px(),
        None => 0,
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setInset(
    _env: JNIEnv,
    _class: JClass,
    inset: jint,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_inset(inset) as jboolean,
        None => 0,
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_resize(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.resize(width as f32, height as f32);
        }
    })
}

/// Выбрать язык раскладки (код как в `Lang::code`); `true`, если раскладка изменилась.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setLang(
    _env: JNIEnv,
    _class: JClass,
    code: jint,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_lang(Lang::from_code(code)) as jboolean,
        None => 0,
    })
}

/// Загрузить словарь языка из текста файла `dict/<язык>.txt`. Возвращает число слов (0 — ошибка).
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_dictLoad(
    mut env: JNIEnv,
    _class: JClass,
    lang: jint,
    text: JString,
) -> jint {
    guard(0, || {
        let parsed: Option<String> = env.get_string(&text).ok().map(|s| s.into());
        match parsed {
            Some(s) => dictionary::load(Lang::from_code(lang), &s) as jint,
            None => {
                clear_exception(&mut env);
                0
            }
        }
    })
}

/// Загрузить личный словарь языка из текста файла `user_words_<язык>.txt`. Возвращает число слов.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_userDictLoad(
    mut env: JNIEnv,
    _class: JClass,
    lang: jint,
    text: JString,
) -> jint {
    guard(0, || {
        let parsed: Option<String> = env.get_string(&text).ok().map(|s| s.into());
        match parsed {
            Some(s) => dictionary::user_load(Lang::from_code(lang), &s) as jint,
            None => {
                clear_exception(&mut env);
                0
            }
        }
    })
}

/// Текст личного словаря языка для сохранения в файл (пустая строка — слов нет).
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_userDictText(
    mut env: JNIEnv,
    _class: JClass,
    lang: jint,
) -> jstring {
    guard(std::ptr::null_mut(), || {
        let text = dictionary::user_text(Lang::from_code(lang));
        match env.new_string(text) {
            Ok(s) => s.into_raw(),
            Err(_) => {
                clear_exception(&mut env);
                std::ptr::null_mut()
            }
        }
    })
}

/// Забыть одно личное слово языка (в памяти; файл обновляет Kotlin). `true` — слово было.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_userDictRemove(
    mut env: JNIEnv,
    _class: JClass,
    lang: jint,
    word: JString,
) -> jboolean {
    guard(0, || {
        let parsed: Option<String> = env.get_string(&word).ok().map(|s| s.into());
        match parsed {
            Some(s) => dictionary::user_remove(Lang::from_code(lang), &s) as jboolean,
            None => {
                clear_exception(&mut env);
                0
            }
        }
    })
}

/// Забыть все личные слова (в памяти; файлы удаляет Kotlin).
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_userDictClear(_env: JNIEnv, _class: JClass) {
    guard((), dictionary::user_clear)
}

/// Запоминать ли набранные слова в текущем поле (настройка и тип поля).
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setLearning(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.set_learning(enabled != 0);
        }
    })
}

/// Дополнительный ряд кнопок. `true` — высота клавиатуры изменилась.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setExtraRow(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_extra_row(enabled != 0) as jboolean,
        None => 0,
    })
}

/// Стиль нейросети для подписи кнопки дополнительного ряда.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setFormat(
    _env: JNIEnv,
    _class: JClass,
    mask: jint,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.set_format(mask as u8);
        }
    })
}

/// Загруженные модели нейросети для подписи крайней кнопки дополнительного ряда:
/// номер выбранной (с нуля) и сколько их всего.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setModel(
    _env: JNIEnv,
    _class: JClass,
    index: jint,
    count: jint,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.set_model(index.max(0) as usize, count.max(0) as usize);
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setAiStyle(
    _env: JNIEnv,
    _class: JClass,
    style: jint,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.set_ai_style(style);
        }
    })
}

/// Настройка «Ставить пробел автоматически»: пробел после слова, введённого свайпом.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setAutoSpace(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.set_auto_space(enabled != 0);
        }
    })
}

/// Плавающий режим клавиатуры (сохранённая настройка; дальше его меняет кнопка в меню настроек).
/// `true` — режим изменился: высоту окна клавиатуры надо пересчитать.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setFloating(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_floating(enabled != 0) as jboolean,
        None => 0,
    })
}

/// Сохранённое положение плавающей панели (тысячные доли, 0…1000). `true` — положение изменилось.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setFloatPos(
    _env: JNIEnv,
    _class: JClass,
    x: jint,
    y: jint,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_float_pos(x, y) as jboolean,
        None => 0,
    })
}

/// Высота экрана (px). `true` — высоту окна клавиатуры надо пересчитать.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setScreenHeight(
    _env: JNIEnv,
    _class: JClass,
    px: jint,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_screen_height(px) as jboolean,
        None => 0,
    })
}

/// Сохранённая высота клавиатуры (тысячные доли, 1000 — стандартная). `true` — высота изменилась.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setScale(
    _env: JNIEnv,
    _class: JClass,
    permille: jint,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_scale(permille) as jboolean,
        None => 0,
    })
}

/// Где окно клавиатуры на экране по вертикали (`rawY − y` касания), px: хвостик меняет высоту окна,
/// поэтому палец считается в координатах экрана.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setScreenOffset(
    _env: JNIEnv,
    _class: JClass,
    dy: jfloat,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.set_screen_offset(dy);
        }
    })
}

/// Граница области касания хвостика изменения размера в px (0 — left, 1 — top, 2 — right, 3 — bottom);
/// −1 — хвостика нет. Kotlin по ней оставляет приложению касания мимо хвостика.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_tailBound(
    _env: JNIEnv,
    _class: JClass,
    side: jint,
) -> jint {
    guard(-1, || match lock().as_ref() {
        Some(ui) => ui.kb.tail_bound(side),
        None => -1,
    })
}

/// Граница плавающей панели в px (0 — left, 1 — top, 2 — right, 3 — bottom); −1 — режим выключен.
/// Kotlin по ней задаёт область касаний окна: вне панели касания уходят в приложение.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_panelBound(
    _env: JNIEnv,
    _class: JClass,
    side: jint,
) -> jint {
    guard(-1, || match lock().as_ref() {
        Some(ui) => ui.kb.panel_bound(side),
        None => -1,
    })
}

/// Сколько записей в буфере обмена (их хранит Kotlin). `true` — число изменилось: перерисовать.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setClipCount(
    _env: JNIEnv,
    _class: JClass,
    count: jint,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_clip_count(count.max(0) as usize) as jboolean,
        None => 0,
    })
}

/// Открыта ли панель буфера обмена.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_clipOpen(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    guard(0, || match lock().as_ref() {
        Some(ui) => ui.kb.clip_open() as jboolean,
        None => 0,
    })
}

/// Граница карточки записи `index` в px (0 — left, 1 — top, 2 — right, 3 — bottom); при `index` < 0 —
/// граница всей панели буфера обмена. −1 — панель закрыта или такой карточки нет.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_clipCard(
    _env: JNIEnv,
    _class: JClass,
    index: jint,
    side: jint,
) -> jint {
    guard(-1, || match lock().as_ref() {
        Some(ui) => {
            let rect = if index < 0 {
                ui.kb.clip_panel()
            } else {
                ui.kb.clip_card(index as usize)
            };
            match rect {
                Some(r) => (match side {
                    0 => r.left,
                    1 => r.top,
                    2 => r.right,
                    _ => r.bottom,
                })
                .round() as jint,
                None => -1,
            }
        }
        None => -1,
    })
}

/// Закрыть панель буфера обмена или шаблонов (клавиатура возвращается к буквам). `true` — панель была открыта.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_closePanels(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.close_panels() as jboolean,
        None => 0,
    })
}

/// Сколько шаблонов сохранено (их хранит Kotlin). `true` — число изменилось: перерисовать.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setTmplCount(
    _env: JNIEnv,
    _class: JClass,
    count: jint,
) -> jboolean {
    guard(0, || match lock().as_mut() {
        Some(ui) => ui.kb.set_tmpl_count(count.max(0) as usize) as jboolean,
        None => 0,
    })
}

/// Открыта ли панель шаблонов.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_tmplOpen(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    guard(0, || match lock().as_ref() {
        Some(ui) => ui.kb.tmpl_open() as jboolean,
        None => 0,
    })
}

/// Граница карточки шаблона `index` в px (0 — left, 1 — top, 2 — right, 3 — bottom); при `index` < 0 —
/// граница всей панели шаблонов. −1 — панель закрыта или такой карточки нет.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_tmplCard(
    _env: JNIEnv,
    _class: JClass,
    index: jint,
    side: jint,
) -> jint {
    guard(-1, || match lock().as_ref() {
        Some(ui) => {
            let rect = if index < 0 {
                ui.kb.tmpl_panel()
            } else {
                ui.kb.tmpl_card(index as usize)
            };
            match rect {
                Some(r) => (match side {
                    0 => r.left,
                    1 => r.top,
                    2 => r.right,
                    _ => r.bottom,
                })
                .round() as jint,
                None => -1,
            }
        }
        None => -1,
    })
}

/// Для полосы прокрутки панели шаблонов: 0 — первый видимый ряд карточек, 1 — всего рядов,
/// 2 — сколько рядов видно сразу.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_tmplScroll(
    _env: JNIEnv,
    _class: JClass,
    what: jint,
) -> jint {
    guard(0, || match lock().as_ref() {
        Some(ui) => ui.kb.tmpl_scroll_info(what),
        None => 0,
    })
}

/// Цвет подписей клавиатуры (ARGB): им Kotlin рисует текст записей буфера обмена.
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_clipInk(_env: JNIEnv, _class: JClass) -> jint {
    guard(-1, || match lock().as_ref() {
        Some(ui) => ui.kb.text_color() as jint,
        None => -1,
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_reset(
    _env: JNIEnv,
    _class: JClass,
    ime_options: jint,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.reset(ime_options);
        }
    })
}

/// Повторный запуск ввода в том же поле: как `reset`, но открытое меню настроек остаётся
/// (смена режима клавиатуры заставляет приложение заново запускать ввод).
#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_restart(
    _env: JNIEnv,
    _class: JClass,
    ime_options: jint,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.restart(ime_options);
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_touch(
    mut env: JNIEnv,
    _class: JClass,
    action: jint,
    id: jint,
    x: jfloat,
    y: jfloat,
    time: jlong,
) -> jint {
    guard(0, || {
        let action = match action {
            0 => TouchAction::Down,
            1 => TouchAction::Up,
            2 => TouchAction::Move,
            _ => TouchAction::Cancel,
        };
        let mut effects = Vec::new();
        let (outcome, service, view) = {
            let mut g = lock();
            let Some(ui) = g.as_mut() else { return 0 };
            let outcome = ui.kb.touch(action, id, x, y, time, &mut effects);
            (outcome, ui.service.clone(), ui.view.clone())
        };
        run_effects(&mut env, &service, &view, effects);
        (outcome.invalidate as jint)
            | ((outcome.start_tick as jint) << 1)
            | ((outcome.relayout as jint) << 2)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_tick(
    mut env: JNIEnv,
    _class: JClass,
    now: jlong,
) -> jboolean {
    guard(0, || {
        let mut effects = Vec::new();
        let (again, service, view) = {
            let mut g = lock();
            let Some(ui) = g.as_mut() else { return 0 };
            let again = ui.kb.tick(now, &mut effects);
            (again, ui.service.clone(), ui.view.clone())
        };
        run_effects(&mut env, &service, &view, effects);
        again as jboolean
    })
}

// -------------------------------------------------------------- отрисовка

fn set_color(env: &mut JNIEnv, paint: &GlobalRef, argb: u32) -> JResult<()> {
    env.call_method(paint, "setColor", "(I)V", &[JValue::Int(argb as i32)])
        .map(|_| ())
}

fn set_text_size(env: &mut JNIEnv, paint: &GlobalRef, size: f32) -> JResult<()> {
    env.call_method(paint, "setTextSize", "(F)V", &[JValue::Float(size)])
        .map(|_| ())
}

fn draw_text(
    env: &mut JNIEnv,
    canvas: &JObject,
    paint: &GlobalRef,
    text: &str,
    x: f32,
    y: f32,
) -> JResult<()> {
    let s = env.new_string(text)?;
    env.call_method(
        canvas,
        "drawText",
        "(Ljava/lang/String;FFLandroid/graphics/Paint;)V",
        &[
            JValue::Object(&s),
            JValue::Float(x),
            JValue::Float(y),
            JValue::Object(paint.as_obj()),
        ],
    )?;
    let _ = env.delete_local_ref(s);
    Ok(())
}

fn draw_round_rect(
    env: &mut JNIEnv,
    canvas: &JObject,
    paint: &GlobalRef,
    r: Rect,
    radius: f32,
) -> JResult<()> {
    env.call_method(
        canvas,
        "drawRoundRect",
        "(FFFFFFLandroid/graphics/Paint;)V",
        &[
            JValue::Float(r.left),
            JValue::Float(r.top),
            JValue::Float(r.right),
            JValue::Float(r.bottom),
            JValue::Float(radius),
            JValue::Float(radius),
            JValue::Object(paint.as_obj()),
        ],
    )
    .map(|_| ())
}

/// Линия свайпа за пальцем: одним вызовом `Canvas.drawLines` (звенья — массив float x0,y0,x1,y1…).
fn draw_trail(
    env: &mut JNIEnv,
    canvas: &JObject,
    paint: &GlobalRef,
    trail: &[(f32, f32)],
    color: u32,
    width: f32,
) -> JResult<()> {
    if trail.len() < 2 {
        return Ok(());
    }
    let mut coords: Vec<f32> = Vec::with_capacity((trail.len() - 1) * 4);
    for w in trail.windows(2) {
        coords.extend_from_slice(&[w[0].0, w[0].1, w[1].0, w[1].1]);
    }
    let arr = env.new_float_array(coords.len() as i32)?;
    env.set_float_array_region(&arr, 0, &coords)?;
    let arr_obj = JObject::from(arr);

    set_color(env, paint, color)?;
    env.call_method(paint, "setStrokeWidth", "(F)V", &[JValue::Float(width)])?;
    // Paint.Cap.ROUND: стыки звеньев без щелей.
    let cap = env
        .get_static_field(
            "android/graphics/Paint$Cap",
            "ROUND",
            "Landroid/graphics/Paint$Cap;",
        )?
        .l()?;
    env.call_method(
        paint,
        "setStrokeCap",
        "(Landroid/graphics/Paint$Cap;)V",
        &[JValue::Object(&cap)],
    )?;
    env.call_method(
        canvas,
        "drawLines",
        "([FLandroid/graphics/Paint;)V",
        &[JValue::Object(&arr_obj), JValue::Object(paint.as_obj())],
    )?;
    let _ = env.delete_local_ref(arr_obj);
    Ok(())
}

/// Палитра выбора цвета (открывается из меню): картинка целиком, один пиксель к одному.
fn draw_picker(
    env: &mut JNIEnv,
    canvas: &JObject,
    paint: &GlobalRef,
    picker: &PickerFrame,
) -> JResult<()> {
    if picker.width == 0 || picker.height == 0 || picker.pixels.len() < picker.width * picker.height
    {
        return Ok(());
    }
    let colors = env.new_int_array(picker.pixels.len() as i32)?;
    env.set_int_array_region(&colors, 0, &picker.pixels)?;
    let colors_obj = JObject::from(colors);
    let config = env
        .get_static_field(
            "android/graphics/Bitmap$Config",
            "ARGB_8888",
            "Landroid/graphics/Bitmap$Config;",
        )?
        .l()?;
    let bitmap = env
        .call_static_method(
            "android/graphics/Bitmap",
            "createBitmap",
            "([IIILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",
            &[
                JValue::Object(&colors_obj),
                JValue::Int(picker.width as i32),
                JValue::Int(picker.height as i32),
                JValue::Object(&config),
            ],
        )?
        .l()?;
    // Непрозрачная кисть: на картинку действует её прозрачность.
    set_color(env, paint, 0xFFFF_FFFF)?;
    env.call_method(
        canvas,
        "drawBitmap",
        "(Landroid/graphics/Bitmap;FFLandroid/graphics/Paint;)V",
        &[
            JValue::Object(&bitmap),
            JValue::Float(picker.left),
            JValue::Float(picker.top),
            JValue::Object(paint.as_obj()),
        ],
    )?;
    env.call_method(&bitmap, "recycle", "()V", &[])?;
    let _ = env.delete_local_ref(bitmap);
    let _ = env.delete_local_ref(config);
    let _ = env.delete_local_ref(colors_obj);
    Ok(())
}

fn draw_impl(env: &mut JNIEnv, canvas: &JObject) -> JResult<()> {
    let (frame, paint) = {
        let g = lock();
        match g.as_ref() {
            Some(ui) => (ui.kb.frame(), ui.paint.clone()),
            None => return Ok(()),
        }
    };

    // Фон: всё окно или, в плавающем режиме, только закруглённая панель (остальное прозрачно).
    // Над фоном без плавающего режима может стоять хвостик изменения размера (полоса над ним прозрачна).
    set_color(env, &paint, frame.bg)?;
    match frame.panel {
        Some(panel) => draw_round_rect(env, canvas, &paint, panel, frame.panel_corner)?,
        None => {
            if let Some(tail) = frame.tail {
                draw_round_rect(env, canvas, &paint, tail, frame.panel_corner)?;
            }
            env.call_method(
                canvas,
                "drawRect",
                "(FFFFLandroid/graphics/Paint;)V",
                &[
                    JValue::Float(0.0),
                    JValue::Float(frame.body_top),
                    JValue::Float(frame.width),
                    JValue::Float(frame.height),
                    JValue::Object(paint.as_obj()),
                ],
            )?;
        }
    }
    // Ручка перетаскивания плавающей панели или хвостика изменения размера.
    if let Some(handle) = frame.handle {
        set_color(env, &paint, frame.handle_color)?;
        let radius = (handle.bottom - handle.top) / 2.0;
        draw_round_rect(env, canvas, &paint, handle, radius)?;
    }

    // Палитра выбора цвета (меню настроек): на месте верхних рядов, клавиш там нет.
    if let Some(picker) = &frame.picker {
        draw_picker(env, canvas, &paint, picker)?;
    }

    // Метрики шрифта для крупного, мелкого и подсказочного размера: (ascent, descent).
    let mut metrics = [(0.0f32, 0.0f32); 3];
    for (i, size) in [frame.big_text, frame.small_text, frame.hint_text]
        .iter()
        .enumerate()
    {
        set_text_size(env, &paint, *size)?;
        let ascent = env.call_method(&paint, "ascent", "()F", &[])?.f()?;
        let descent = env.call_method(&paint, "descent", "()F", &[])?.f()?;
        metrics[i] = (ascent, descent);
    }
    let mut current_size = frame.hint_text; // последний выставленный размер

    for key in &frame.keys {
        set_color(env, &paint, key.color)?;
        env.call_method(
            canvas,
            "drawRoundRect",
            "(FFFFFFLandroid/graphics/Paint;)V",
            &[
                JValue::Float(key.rect.left),
                JValue::Float(key.rect.top),
                JValue::Float(key.rect.right),
                JValue::Float(key.rect.bottom),
                JValue::Float(frame.corner),
                JValue::Float(frame.corner),
                JValue::Object(paint.as_obj()),
            ],
        )?;

        if key.label.is_empty() {
            continue;
        }
        set_color(env, &paint, frame.text_color)?;
        let size = if key.small {
            frame.small_text
        } else {
            frame.big_text
        };
        if (size - current_size).abs() > 0.01 {
            set_text_size(env, &paint, size)?;
            current_size = size;
        }
        let (ascent, descent) = metrics[if key.small { 1 } else { 0 }];
        let baseline = key.rect.center_y() - (descent + ascent) / 2.0;
        draw_text(
            env,
            canvas,
            &paint,
            key.label.as_str(),
            key.rect.center_x(),
            baseline,
        )?;

        // Подсказка долгого нажатия («ё» над «е») — приглушённо, в правом верхнем углу.
        if !key.hint.is_empty() {
            set_color(env, &paint, frame.hint_color)?;
            if (frame.hint_text - current_size).abs() > 0.01 {
                set_text_size(env, &paint, frame.hint_text)?;
                current_size = frame.hint_text;
            }
            let hint_ascent = metrics[2].0;
            let hint_x = key.rect.right - frame.hint_text * 0.75;
            let hint_y = key.rect.top + frame.hint_text * 0.35 - hint_ascent;
            draw_text(env, canvas, &paint, key.hint.as_str(), hint_x, hint_y)?;
        }
    }

    // Значки кнопок (шестерёнки, плавающий режим) — поверх клавиш, как картинка палитры.
    for icon in &frame.icons {
        draw_picker(env, canvas, &paint, icon)?;
    }

    // Линия свайпа — поверх клавиш.
    draw_trail(
        env,
        canvas,
        &paint,
        &frame.trail,
        frame.trail_color,
        frame.trail_width,
    )?;
    Ok(())
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_draw(
    mut env: JNIEnv,
    _class: JClass,
    canvas: JObject,
) {
    guard((), || {
        if draw_impl(&mut env, &canvas).is_err() {
            clear_exception(&mut env);
        }
    })
}

// ------------------------------------------------------------ цвет

/// Палитра выбора цвета на экране настроек.
static PICKER: Mutex<Picker> = Mutex::new(Picker::new());

fn picker() -> MutexGuard<'static, Picker> {
    PICKER.lock().unwrap_or_else(|e| e.into_inner())
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_setColor(
    _env: JNIEnv,
    _class: JClass,
    value: jint,
) {
    guard((), || {
        if let Some(ui) = lock().as_mut() {
            ui.kb.set_color(value as u32);
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_isLight(
    _env: JNIEnv,
    _class: JClass,
    value: jint,
) -> jboolean {
    color::is_light(value as u32) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_pickerSet(
    _env: JNIEnv,
    _class: JClass,
    value: jint,
) {
    guard((), || picker().set(value as u32))
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_pickerHit(
    _env: JNIEnv,
    _class: JClass,
    x: jfloat,
    y: jfloat,
    height: jfloat,
) -> jint {
    guard(color::PART_NONE, || picker().hit(x, y, height))
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_pickerMove(
    _env: JNIEnv,
    _class: JClass,
    part: jint,
    x: jfloat,
    y: jfloat,
    height: jfloat,
) -> jint {
    guard(0, || picker().drag(part, x, y, height) as jint)
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_pickerPixels(
    mut env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
) -> jintArray {
    guard(std::ptr::null_mut(), || {
        let pixels = picker().pixels(width.max(0) as usize, height.max(0) as usize);
        let array = env.new_int_array(pixels.len() as i32).and_then(|a| {
            env.set_int_array_region(&a, 0, &pixels)?;
            Ok(a.into_raw())
        });
        array.unwrap_or_else(|_| {
            clear_exception(&mut env);
            std::ptr::null_mut()
        })
    })
}

// ------------------------------------------------------- экран-помощник

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_settingsCreate(
    mut env: JNIEnv,
    _class: JClass,
    activity: JObject,
) {
    guard((), || {
        if settings::build(&mut env, &activity).is_err() {
            clear_exception(&mut env);
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_swipeglide_Native_settingsClick(
    mut env: JNIEnv,
    _class: JClass,
    activity: JObject,
    id: jint,
) {
    guard((), || {
        if settings::click(&mut env, &activity, id).is_err() {
            clear_exception(&mut env);
        }
    })
}
