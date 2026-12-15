// Версия: 1.4 (15.12)
//! Экран-помощник: включить клавиатуру, выбрать её и проверить набор.
//! Интерфейс собирается из Rust через JNI; Activity-оболочка на Kotlin
//! реализует View.OnClickListener и передаёт нажатия сюда.

use jni::errors::Result as JResult;
use jni::objects::{JObject, JValue};
use jni::JNIEnv;

use crate::dictionary;

const ID_ENABLE: i32 = 1001;
const ID_CHOOSE: i32 = 1002;
const ID_UPDATE: i32 = 1003;
/// TextView со статусом обновления: Kotlin (Updater) находит его по этому id.
const ID_UPDATE_STATUS: i32 = 1004;
/// Галочка «Ставить пробел автоматически». Состояние читает и сохраняет Kotlin
/// (SettingsActivity + Prefs): в Rust галочка только создаётся.
const ID_AUTO_SPACE: i32 = 1005;
/// Галочка «Запоминать набранные слова» (состояние — в Kotlin, как у ID_AUTO_SPACE).
const ID_LEARN_WORDS: i32 = 1006;
/// Кнопка «Очистить мои слова»: работа с файлами — в Kotlin (SettingsActivity.clearUserWords).
const ID_CLEAR_WORDS: i32 = 1007;
/// Палитра цвета (ColorPickerView.kt) и кнопка возврата к стандартному (SettingsActivity).
const ID_COLOR: i32 = 1008;
const ID_RESET_COLOR: i32 = 1009;
/// Галочка «Показывать ярлык приложения» (состояние и переключение alias — в Kotlin: Prefs.showIcon).
const ID_SHOW_ICON: i32 = 1010;

const INTRO: &str = "SwipeGlide — клавиатура (каркас).\n\n\
1. Включите её в настройках.\n\
2. Выберите её как текущую.\n\
3. Нажмите в поле ниже и проверьте набор.\n\n\
Язык (русский / English) переключается свайпом по пробелу влево или вправо. \
Долгое нажатие на «е» даёт «ё», на «ь» — «ъ».";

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
    add_button(env, &column, activity, ID_UPDATE, "Проверить обновления")?;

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

    let title = env.new_object(
        "android/widget/TextView",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    set_text(env, &title, "Цвет клавиатуры")?;
    env.call_method(&title, "setTextSize", "(F)V", &[JValue::Float(16.0)])?;
    add_view(env, &column, &title)?;

    let picker = env.new_object(
        "com/swipeglide/ColorPickerView",
        "(Landroid/content/Context;)V",
        &[JValue::Object(activity)],
    )?;
    env.call_method(&picker, "setId", "(I)V", &[JValue::Int(ID_COLOR)])?;
    add_view(env, &column, &picker)?;
    add_button(env, &column, activity, ID_RESET_COLOR, "Стандартный цвет")?;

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
        ID_UPDATE => {
            // Вся работа с сетью и установщиком — в Kotlin (Updater.kt): нужны Android API.
            env.call_method(activity, "checkForUpdate", "()V", &[])?;
        }
        ID_CLEAR_WORDS => {
            // Файлы личного словаря удаляет Kotlin (UserWords).
            env.call_method(activity, "clearUserWords", "()V", &[])?;
        }
        _ => {}
    }
    Ok(())
}
