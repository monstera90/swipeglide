package com.swipeglide
// Версия: 1.0 (14.12)

import android.content.Context

/** Настройки клавиатуры в SharedPreferences. Сейчас — только выбранный язык. */
object Prefs {
    private const val FILE = "swipeglide"
    private const val KEY_LANG = "lang"

    /** Код языка как в Rust (layout::Lang::code): 0 — русский (по умолчанию), 1 — English. */
    fun lang(context: Context): Int =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).getInt(KEY_LANG, 0)

    fun setLang(context: Context, code: Int) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putInt(KEY_LANG, code).apply()
    }
}
