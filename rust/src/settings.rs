// Версия: 1.11 (17.12)
//! Экран-помощник: включить клавиатуру, выбрать её и проверить набор.
//! Интерфейс собирается из Rust через JNI; Activity-оболочка на Kotlin
//! реализует View.OnClickListener и передаёт нажатия сюда.

use jni::errors::Result as JResult;
use jni::objects::{JObject, JValue};
use jni::JNIEnv;

use crate::dictionary;

const ID_ENABLE: i32 = 1001;
const ID_CHOOSE: i32 = 1002;
// Id 1003 раньше занимала кнопка «Проверить обновления»: теперь она в меню самой клавиатуры.
/// TextView со статусом обновления (тихая проверка при открытии экрана): Kotlin находит его по этому id.
const ID_UPDATE_STATUS: i32 = 1004;
/// Галочка «Ставить пробел автоматически». Состояние читает и сохраняет Kotlin
/// (SettingsActivity + Prefs): в Rust галочка только создаётся.
const ID_AUTO_SPACE: i32 = 1005;
/// Галочка «Запоминать набранные слова» (состояние — в Kotlin, как у ID_AUTO_SPACE).
const ID_LEARN_WORDS: i32 = 1006;
/// Кнопка «Очистить мои слова»: работа с файлами — в Kotlin (SettingsActivity.clearUserWords).
const ID_CLEAR_WORDS: i32 = 1007;
// Id 1008 и 1009 раньше занимали палитра цвета и кнопка «Стандартный цвет»: теперь цвет
// выбирается только на самой клавиатуре (меню «🎨»), поэтому на этом экране их нет.
/// Галочка «Показывать ярлык приложения» (состояние и переключение alias — в Kotlin: Prefs.showIcon).
const ID_SHOW_ICON: i32 = 1010;
/// Галочка «Дополнительный ряд кнопок» (состояние — в Kotlin: Prefs.extraRow).
const ID_EXTRA_ROW: i32 = 1011;
/// Кнопка «Синхронизация» (экран открывает Kotlin: SettingsActivity).
const ID_SYNC: i32 = 1012;

const INTRO: &str = "SwipeGlide — клавиатура (каркас).\n\n\
1. Включите её в настройках.\n\
2. Выберите её как текущую.\n\
3. Нажмите в поле ниже и проверьте набор.\n\n\
Язык (русский / English) переключается свайпом по пробелу влево или вправо. \
Долгое нажатие на «е» даёт «ё», на «ь» — «ъ». \
Функции нейросети — на дополнительном ряду кнопок (галочка ниже). \
Модель и стиль — кнопка «AI» в меню «⚙» клавиатуры.";

fn set_text(env: &mut JNIEnv, view: &JObject, text: &str) -> JResult<()> {
    let s = env.new_string(text)?;
    env.call_method(
        view,
        "setText",
        "(Ljava/lang/CharSequence;)V",
        &[JValue::Object(&s)],
    )?;
    Ok(())
}

fn add_view(env: &mut JNIEnv, column: &JObject, child: &JObject) -> JResult<()> {
    env.call_method(
        column,
        "addView",
        "(Landroid/view/View;)V",
        &[JValue::Object(child)],
    )?;
    Ok(())
}

fn add_checkbox(
    env: &mut JNIEnv,
    column: &JObject,
    activity: &JObject,
    id: i32,
    text: &str,
) -> JResult<()> {
    let check = env.new_object(
        "android/widget/CheckBox",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    set_text(env, &check, text)?;
    env.call_method(&check, "setId", "(I)V", &[JValue::Int(id)])?;
    env.call_method(
        &check,
        "setOnClickListener",
        "(Landroid/view/View$OnClickListener;)V",
        &[JValue::Object(activity)],
    )?;
    add_view(env, column, &check)
}

fn add_button(
    env: &mut JNIEnv,
    column: &JObject,
    activity: &JObject,
    id: i32,
    text: &str,
) -> JResult<()> {
    let button = env.new_object(
        "android/widget/Button",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    set_text(env, &button, text)?;
    env.call_method(&button, "setId", "(I)V", &[JValue::Int(id)])?;
    env.call_method(
        &button,
        "setOnClickListener",
        "(Landroid/view/View$OnClickListener;)V",
        &[JValue::Object(activity)],
    )?;
    add_view(env, column, &button)
}

pub fn build(env: &mut JNIEnv, activity: &JObject) -> JResult<()> {
    let resources = env
        .call_method(
            activity,
            "getResources",
            "()Landroid/content/res/Resources;",
            &[],
        )?
        .l()?;
    let metrics = env
        .call_method(
            &resources,
            "getDisplayMetrics",
            "()Landroid/util/DisplayMetrics;",
            &[],
        )?
        .l()?;
    let density = env.get_field(&metrics, "density", "F")?.f()?;
    let pad = (16.0 * density) as i32;

    let column = env.new_object(
        "android/widget/LinearLayout",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    env.call_method(&column, "setOrientation", "(I)V", &[JValue::Int(1)])?;
    env.call_method(
        &column,
        "setPadding",
        "(IIII)V",
        &[
            JValue::Int(pad),
            JValue::Int(pad),
            JValue::Int(pad),
            JValue::Int(pad),
        ],
    )?;

    let intro = env.new_object(
        "android/widget/TextView",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    set_text(env, &intro, INTRO)?;
    env.call_method(&intro, "setTextSize", "(F)V", &[JValue::Float(16.0)])?;
    add_view(env, &column, &intro)?;

    add_button(env, &column, activity, ID_ENABLE, "1. Включить клавиатуру")?;
    add_button(env, &column, activity, ID_CHOOSE, "2. Выбрать SwipeGlide")?;

    add_checkbox(
        env,
        &column,
        activity,
        ID_EXTRA_ROW,
        "Дополнительный ряд кнопок клавиатуры (нужен для AI-функций)",
    )?;
    add_checkbox(
        env,
        &column,
        activity,
        ID_AUTO_SPACE,
        "Ставить пробел автоматически (после ввода свайпом)",
    )?;
    add_checkbox(
        env,
        &column,
        activity,
        ID_LEARN_WORDS,
        "Запоминать набранные слова (получают приоритет при свайпе)",
    )?;
    add_checkbox(
        env,
        &column,
        activity,
        ID_SHOW_ICON,
        "Показывать ярлык приложения",
    )?;
    add_button(env, &column, activity, ID_CLEAR_WORDS, "Очистить мои слова")?;

    add_button(env, &column, activity, ID_SYNC, "Синхронизация устройств")?;

    let status = env.new_object(
        "android/widget/TextView",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    env.call_method(&status, "setId", "(I)V", &[JValue::Int(ID_UPDATE_STATUS)])?;
    add_view(env, &column, &status)?;

    // Сколько слов загружено в словари (если «не загружен» — словарь не попал в сборку).
    let dicts = env.new_object(
        "android/widget/TextView",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    set_text(env, &dicts, &dictionary::summary())?;
    add_view(env, &column, &dicts)?;

    let field = env.new_object(
        "android/widget/EditText",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    let hint = env.new_string("Здесь можно проверить набор")?;
    env.call_method(
        &field,
        "setHint",
        "(Ljava/lang/CharSequence;)V",
        &[JValue::Object(&hint)],
    )?;
    add_view(env, &column, &field)?;

    let scroll = env.new_object(
        "android/widget/ScrollView",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    env.call_method(&scroll, "setFitsSystemWindows", "(Z)V", &[JValue::Bool(1)])?;
    add_view(env, &scroll, &column)?;
    env.call_method(
        activity,
        "setContentView",
        "(Landroid/view/View;)V",
        &[JValue::Object(&scroll)],
    )?;
    Ok(())
}

pub fn click(env: &mut JNIEnv, activity: &JObject, id: i32) -> JResult<()> {
    match id {
        ID_ENABLE => {
            // Settings.ACTION_INPUT_METHOD_SETTINGS
            let action = env.new_string("android.settings.INPUT_METHOD_SETTINGS")?;
            let intent = env.new_object(
                "android/content/Intent",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&action)],
            )?;
            env.call_method(
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent)],
            )?;
        }
        ID_CHOOSE => {
            // Context.INPUT_METHOD_SERVICE
            let name = env.new_string("input_method")?;
            let imm = env
                .call_method(
                    activity,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&name)],
                )?
                .l()?;
            env.call_method(&imm, "showInputMethodPicker", "()V", &[])?;
        }
        ID_CLEAR_WORDS => {
            // Файлы личного словаря удаляет Kotlin (UserWords).
            env.call_method(activity, "clearUserWords", "()V", &[])?;
        }
        _ => {}
    }
    Ok(())
}
