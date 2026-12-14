package com.swipeglide
// Версия: 1.0 (14.12)

import android.content.Context

/**
 * Загрузка словарей из assets (dict/ru.txt, dict/en.txt) в Rust. Файлы собирает workflow
 * скриптом tools/build_dict.py; если их нет в сборке, словарь просто остаётся незагруженным
 * (экран-помощник покажет «не загружен»), клавиатура работает как раньше.
 */
object Dictionaries {
    // Код языка как в Rust (layout::Lang::code) и путь к файлу в assets.
    private val files = listOf(0 to "dict/ru.txt", 1 to "dict/en.txt")

    @Volatile
    private var loaded = false

    @Synchronized
    fun load(context: Context) {
        if (loaded) return
        var all = true
        for ((lang, path) in files) {
            val ok = runCatching {
                val text = context.assets.open(path).use { it.readBytes().toString(Charsets.UTF_8) }
                Native.dictLoad(lang, text) > 0
            }.getOrDefault(false)
            if (!ok) all = false
        }
        loaded = all
    }
}
