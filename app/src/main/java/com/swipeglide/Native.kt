package com.swipeglide
// Версия: 1.3 (14.12)

import android.graphics.Canvas

/**
 * Мост в Rust-библиотеку libswipeglide.so (исходники — папка rust/).
 * Здесь только объявления: вся логика клавиатуры написана на Rust.
 */
object Native {
    init {
        System.loadLibrary("swipeglide")
    }

    // Клавиатура
    @JvmStatic external fun attach(service: Any, view: Any, density: Float, sp: Float)
    @JvmStatic external fun height(): Int
    @JvmStatic external fun setInset(inset: Int): Boolean
    @JvmStatic external fun resize(width: Int, height: Int)
    @JvmStatic external fun reset(imeOptions: Int)

    /** Язык раскладки: код как в Rust (0 — русский, 1 — English). true — раскладка изменилась. */
    @JvmStatic external fun setLang(code: Int): Boolean

    /** Ставить ли пробел после слова, введённого свайпом (настройка «Ставить пробел автоматически»). */
    @JvmStatic external fun setAutoSpace(enabled: Boolean)

    /** Плавающий режим клавиатуры (настройка из Prefs; дальше его меняет кнопка в меню настроек). */
    @JvmStatic external fun setFloating(enabled: Boolean)

    /** Словарь языка из текста файла dict/<язык>.txt. Возвращает число слов (0 — ошибка). */
    @JvmStatic external fun dictLoad(lang: Int, text: String): Int

    /** Личный словарь языка из текста файла user_words_<язык>.txt. Возвращает число слов. */
    @JvmStatic external fun userDictLoad(lang: Int, text: String): Int

    /** Текст личного словаря языка для сохранения в файл (пустая строка — слов нет). */
    @JvmStatic external fun userDictText(lang: Int): String?

    /** Забыть все личные слова в памяти. */
    @JvmStatic external fun userDictClear()

    /** Запоминать ли набранные слова в текущем поле. */
    @JvmStatic external fun setLearning(enabled: Boolean)
    @JvmStatic external fun draw(canvas: Canvas)

    /** action: 0 down, 1 up, 2 move, 3 cancel. Результат: бит 0 — перерисовать, бит 1 — запустить таймер. */
    @JvmStatic external fun touch(action: Int, id: Int, x: Float, y: Float, time: Long): Int

    /** true — таймер повтора нужен и дальше. */
    @JvmStatic external fun tick(now: Long): Boolean

    // Экран-помощник
    @JvmStatic external fun settingsCreate(activity: Any)
    @JvmStatic external fun settingsClick(activity: Any, id: Int)
}
