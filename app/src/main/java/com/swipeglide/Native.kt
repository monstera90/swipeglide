package com.swipeglide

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
    @JvmStatic external fun draw(canvas: Canvas)

    /** action: 0 down, 1 up, 2 move, 3 cancel. Результат: бит 0 — перерисовать, бит 1 — запустить таймер. */
    @JvmStatic external fun touch(action: Int, id: Int, x: Float, y: Float, time: Long): Int

    /** true — таймер повтора нужен и дальше. */
    @JvmStatic external fun tick(now: Long): Boolean

    // Экран-помощник
    @JvmStatic external fun settingsCreate(activity: Any)
    @JvmStatic external fun settingsClick(activity: Any, id: Int)
}
