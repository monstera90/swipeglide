package com.swipeglide
// Версия: 1.5 (14.12)

import android.content.Context
import android.content.SharedPreferences

/** Настройки клавиатуры в SharedPreferences: язык, автоматический пробел после свайпа, запоминание слов, плавающий режим, цвет. */
object Prefs {
    private const val FILE = "swipeglide"
    private const val KEY_LANG = "lang"
    private const val KEY_AUTO_SPACE = "auto_space"
    private const val KEY_LEARN_WORDS = "learn_words"
    private const val KEY_FLOATING = "floating"
    private const val KEY_FLOAT_X = "float_x"
    private const val KEY_FLOAT_Y = "float_y"
    const val KEY_COLOR = "color"

    /** Цвет клавиатуры (ARGB), 0 — стандартный. */
    fun color(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_COLOR, 0)

    fun setColor(context: Context, color: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putInt(KEY_COLOR, color).apply()
    }

    /** Следить за изменением настроек. Слушателя должен хранить вызывающий. */
    fun listen(context: Context, listener: SharedPreferences.OnSharedPreferenceChangeListener) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).registerOnSharedPreferenceChangeListener(listener)
    }

    fun unlisten(context: Context, listener: SharedPreferences.OnSharedPreferenceChangeListener) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).unregisterOnSharedPreferenceChangeListener(listener)
    }

    /** Код языка как в Rust (layout::Lang::code): 0 — русский (по умолчанию), 1 — English. */
    fun lang(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_LANG, 0)

    fun setLang(context: Context, code: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putInt(KEY_LANG, code).apply()
    }

    /** Ставить пробел после слова, введённого свайпом. По умолчанию включено. */
    fun autoSpace(context: Context): Boolean =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean(KEY_AUTO_SPACE, true)

    fun setAutoSpace(context: Context, enabled: Boolean) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean(KEY_AUTO_SPACE, enabled).apply()
    }

    /** Запоминать набранные по буквам слова в личный словарь. По умолчанию включено. */
    fun learnWords(context: Context): Boolean =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean(KEY_LEARN_WORDS, true)

    fun setLearnWords(context: Context, enabled: Boolean) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean(KEY_LEARN_WORDS, enabled).apply()
    }

    /** Плавающий режим клавиатуры (кнопка в меню настроек на раскладке знаков). По умолчанию выключен. */
    fun floating(context: Context): Boolean =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean(KEY_FLOATING, false)

    fun setFloating(context: Context, enabled: Boolean) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean(KEY_FLOATING, enabled).apply()
    }

    /** Положение плавающей панели по горизонтали, тысячные доли свободного места (500 — по центру). */
    fun floatX(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_FLOAT_X, 500)

    /** Положение плавающей панели по вертикали, тысячные доли свободного места (1000 — внизу). */
    fun floatY(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_FLOAT_Y, 1000)

    fun setFloatPos(context: Context, x: Int, y: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit()
            .putInt(KEY_FLOAT_X, x).putInt(KEY_FLOAT_Y, y).apply()
    }
}
