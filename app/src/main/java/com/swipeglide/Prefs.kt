package com.swipeglide
// Версия: 1.1 (14.12)

import android.content.Context

/** Настройки клавиатуры в SharedPreferences: выбранный язык и автоматический пробел после свайпа. */
object Prefs {
    private const val FILE = "swipeglide"
    private const val KEY_LANG = "lang"
    private const val KEY_AUTO_SPACE = "auto_space"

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
}
